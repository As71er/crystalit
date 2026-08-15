use std::slice::from_raw_parts;
use std::sync::mpsc;
use std::time::Duration;

use thiserror::Error;
use windows::{
    Foundation::TypedEventHandler,
    Graphics::Capture::{
        Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureSession,
    },
    Win32::{
        Graphics::Direct3D11::{
            D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC,
            D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext, ID3D11Resource,
            ID3D11Texture2D,
        },
        System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess,
    },
    core::{Interface, Ref},
};

#[derive(Error, Debug)]
pub enum SnapshotError {
    #[error("frame capture timed out")]
    Timeout,
    #[error("frame capture channel closed unexpectedly")]
    ChannelClosed,
    #[error("Windows API error")]
    Windows(#[from] windows::core::Error),
    #[error("failed to acquire frame surface")]
    SurfaceAcquisition(#[source] windows::core::Error),
    #[error("failed to create staging texture")]
    StagingTextureCreation(#[source] windows::core::Error),
    #[error("staging texture creation succeeded but returned null")]
    StagingTextureNull,
}

#[derive(Debug)]
pub struct RawFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub struct CaptureFrame(Direct3D11CaptureFrame);

impl CaptureFrame {
    pub fn capture(
        session: &GraphicsCaptureSession,
        frame_pool: &Direct3D11CaptureFramePool,
    ) -> Result<Self, SnapshotError> {
        let (tx, rx) = mpsc::channel::<Direct3D11CaptureFrame>();

        let handler =
            TypedEventHandler::new(move |pool: Ref<'_, Direct3D11CaptureFramePool>, _| {
                if let Ok(frame) = pool.unwrap().TryGetNextFrame() {
                    let _ = tx.send(frame);
                }
                Ok(())
            });

        let _reg_token = frame_pool
            .FrameArrived(&handler)
            .map_err(SnapshotError::SurfaceAcquisition)?;

        session.StartCapture()?;

        let frame = rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => SnapshotError::Timeout,
                mpsc::RecvTimeoutError::Disconnected => SnapshotError::ChannelClosed,
            })?;

        Ok(Self(frame))
    }

    /// GPU frame to a CPU-readable frame
    pub fn into_raw_frame(
        self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
    ) -> Result<RawFrame, SnapshotError> {
        let texture = self.into_texture()?;
        let desc = texture.describe();

        let staging = texture.create_staging(device)?;

        // GPU texture to staging
        let staging_res = staging.as_resource()?;
        let texture_res = texture.as_resource()?;
        unsafe {
            context.CopyResource(&staging_res, &texture_res);
        }

        let mapped = MappedTexture::map(context, &staging, desc)?;
        let data = mapped.to_rgba();

        Ok(RawFrame {
            data,
            width: desc.Width,
            height: desc.Height,
        })
    }

    /// D3D11 texture from the WinRT capture frame
    fn into_texture(self) -> Result<ID3D11Texture2D, SnapshotError> {
        unsafe {
            self.0
                .Surface()
                .map_err(SnapshotError::SurfaceAcquisition)?
                .cast::<IDirect3DDxgiInterfaceAccess>()
                .map_err(SnapshotError::SurfaceAcquisition)?
                .GetInterface::<ID3D11Texture2D>()
                .map_err(SnapshotError::SurfaceAcquisition)
        }
    }
}

trait Texture2DExt {
    fn as_resource(&self) -> Result<ID3D11Resource, SnapshotError>;
    fn describe(&self) -> D3D11_TEXTURE2D_DESC;
    fn create_staging(&self, device: &ID3D11Device) -> Result<ID3D11Texture2D, SnapshotError>;
}

impl Texture2DExt for ID3D11Texture2D {
    fn as_resource(&self) -> Result<ID3D11Resource, SnapshotError> {
        Ok(self.cast::<ID3D11Resource>()?)
    }

    fn describe(&self) -> D3D11_TEXTURE2D_DESC {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { self.GetDesc(&mut desc) };
        desc
    }

    fn create_staging(&self, device: &ID3D11Device) -> Result<ID3D11Texture2D, SnapshotError> {
        let src = self.describe();

        let desc = D3D11_TEXTURE2D_DESC {
            Width: src.Width,
            Height: src.Height,
            MipLevels: 1,
            ArraySize: src.ArraySize,
            Format: src.Format,
            SampleDesc: src.SampleDesc,
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };

        let mut staging: Option<ID3D11Texture2D> = None;
        unsafe {
            device
                .CreateTexture2D(&desc, None, Some(&mut staging))
                .map_err(SnapshotError::StagingTextureCreation)?;
        }

        staging.ok_or(SnapshotError::StagingTextureNull)
    }
}

struct MappedTexture<'a> {
    context: &'a ID3D11DeviceContext,
    resource: ID3D11Resource,
    mapped: D3D11_MAPPED_SUBRESOURCE,
    width: u32,
    height: u32,
}

impl<'a> MappedTexture<'a> {
    fn map(
        context: &'a ID3D11DeviceContext,
        texture: &'a ID3D11Texture2D,
        desc: D3D11_TEXTURE2D_DESC,
    ) -> Result<Self, SnapshotError> {
        let resource = texture.as_resource()?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();

        unsafe {
            context
                .Map(&resource, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(SnapshotError::StagingTextureCreation)?;
        }

        Ok(Self {
            context,
            resource,
            mapped,
            width: desc.Width,
            height: desc.Height,
        })
    }

    /// mapped GPU memory -> Vec<u8> and BGRA -> RGBA
    fn to_rgba(&self) -> Vec<u8> {
        const BYTES_PER_PIXEL: usize = 4;

        let row_pitch = self.mapped.RowPitch as usize;
        let width_bytes = self.width as usize * BYTES_PER_PIXEL;
        let height = self.height as usize;

        let raw = unsafe { from_raw_parts(self.mapped.pData as *const u8, row_pitch * height) };

        raw.chunks_exact(row_pitch)
            .flat_map(|row| &row[..width_bytes])
            .copied()
            .collect::<Vec<u8>>()
            .chunks_exact(BYTES_PER_PIXEL)
            .flat_map(|p| [p[2], p[1], p[0], p[3]])
            .collect()
    }
}

impl<'a> Drop for MappedTexture<'a> {
    fn drop(&mut self) {
        unsafe {
            self.context.Unmap(&self.resource, 0);
        }
    }
}
