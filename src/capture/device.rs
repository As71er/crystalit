use thiserror::Error;
use windows::{
    Graphics::{
        Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::{
                D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice,
                ID3D11Device, ID3D11DeviceContext,
            },
            Dxgi::IDXGIDevice,
        },
        System::WinRT::{
            Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
            Graphics::Capture::IGraphicsCaptureItemInterop,
        },
    },
    core::Interface,
};

#[derive(Error, Debug)]
pub enum DeviceError {
    #[error("Windows API error")]
    Windows(#[from] windows::core::Error),
    #[error("failed to create D3D11 device")]
    D3D11Creation(#[source] windows::core::Error),
    #[error("failed to create WinRT device from DXGI device")]
    WinRTDeviceCreation(#[source] windows::core::Error),
}

#[derive(Error, Debug)]
pub enum CaptureError {
    #[error("Windows API error")]
    Windows(#[from] windows::core::Error),
    #[error("failed to create capture item")]
    ItemCreation(#[source] windows::core::Error),
    #[error("failed to create frame pool")]
    FramePoolCreation(#[source] windows::core::Error),
    #[error("failed to create capture session")]
    SessionCreation(#[source] windows::core::Error),
}

pub struct D3DCaptureDevice {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
}

impl D3DCaptureDevice {
    // Following regex similar new()
    pub fn new() -> Result<Self, DeviceError> {
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;

        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(DeviceError::D3D11Creation)?;
        }

        let d3d11_device = device.expect("D3D11 device creation succeeded but returned no device");
        let d3d11_context =
            context.expect("D3D11 device creation succeeded but returned no context");

        let dx_device = d3d11_device.cast::<IDXGIDevice>()?;
        let winrt_device = unsafe {
            CreateDirect3D11DeviceFromDXGIDevice(&dx_device)
                .map_err(DeviceError::WinRTDeviceCreation)?
                .cast::<IDirect3DDevice>()?
        };

        Ok(Self {
            device: d3d11_device,
            context: d3d11_context,
            winrt_device,
        })
    }

    pub fn from_parts(
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        winrt_device: IDirect3DDevice,
    ) -> Self {
        Self {
            device,
            context,
            winrt_device,
        }
    }

    pub fn device(&self) -> &ID3D11Device {
        &self.device
    }

    pub fn context(&self) -> &ID3D11DeviceContext {
        &self.context
    }

    pub fn winrt_device(&self) -> &IDirect3DDevice {
        &self.winrt_device
    }
}

pub struct CaptureSession {
    frame_pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
}

impl CaptureSession {
    pub fn new(
        item: &GraphicsCaptureItem,
        winrt_device: &IDirect3DDevice,
    ) -> Result<Self, CaptureError> {
        let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            winrt_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            item.Size().map_err(CaptureError::ItemCreation)?,
        )
        .map_err(CaptureError::FramePoolCreation)?;

        let session = frame_pool
            .CreateCaptureSession(item)
            .map_err(CaptureError::SessionCreation)?;

        Ok(Self {
            frame_pool,
            session,
        })
    }

    pub fn for_window(handle: HWND, winrt_device: &IDirect3DDevice) -> Result<Self, CaptureError> {
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
            .map_err(CaptureError::ItemCreation)?;

        let item: GraphicsCaptureItem = unsafe {
            interop
                .CreateForWindow(handle)
                .map_err(CaptureError::ItemCreation)?
        };

        Self::new(&item, winrt_device)
    }

    pub fn from_parts(
        frame_pool: Direct3D11CaptureFramePool,
        session: GraphicsCaptureSession,
    ) -> Self {
        Self {
            frame_pool,
            session,
        }
    }

    pub fn set_cursor_capture(&self, enabled: bool) -> Result<(), CaptureError> {
        Ok(self.session.SetIsCursorCaptureEnabled(enabled)?)
    }

    pub fn frame_pool(&self) -> &Direct3D11CaptureFramePool {
        &self.frame_pool
    }

    pub fn session(&self) -> &GraphicsCaptureSession {
        &self.session
    }
}
