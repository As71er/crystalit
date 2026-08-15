use std::path::Path;

use thiserror::Error;
use windows::{
    Win32::{
        Foundation::{CloseHandle, GENERIC_READ},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_ID_INFO, FILE_SHARE_NONE, FileIdInfo,
            GetFileInformationByHandleEx, OPEN_EXISTING,
        },
    },
    core::HSTRING,
};

#[derive(Error, Debug)]
pub enum FileInfoError {
    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),
    #[error("{field}: expected {expected} bytes, got {got}")]
    BadLength {
        field: String,
        expected: usize,
        got: usize,
    },
}

pub struct FileInfo {
    pub file_id: u128,
    pub vol_serial_number: u64,
}

impl FileInfo {
    pub fn new(file_id: u128, vol_serial_number: u64) -> Self {
        Self {
            file_id,
            vol_serial_number,
        }
    }

    pub fn from_le_bytes(file_ref: &[u8], volume_id: &[u8]) -> Result<Self, FileInfoError> {
        let file_id =
            u128::from_le_bytes(file_ref.try_into().map_err(|_| FileInfoError::BadLength {
                field: "file_ref".to_string(),
                expected: 16,
                got: file_ref.len(),
            })?);

        let vol_serial_number =
            u64::from_le_bytes(volume_id.try_into().map_err(|_| FileInfoError::BadLength {
                field: "volume_id".to_string(),
                expected: 8,
                got: file_ref.len(),
            })?);

        Ok(Self {
            file_id,
            vol_serial_number,
        })
    }

    pub fn to_le_bytes(&self) -> (Vec<u8>, Vec<u8>) {
        (
            self.file_id.to_le_bytes().to_vec(),
            self.vol_serial_number.to_le_bytes().to_vec(),
        )
    }
}

// volume_serial_number and file_index are only in nightly ver, so this will do the work for now
pub fn get_file_id<P: AsRef<Path>>(path: P) -> Result<FileInfo, FileInfoError> {
    let lpfilename = HSTRING::from(path.as_ref());
    let mut file_id_info = FILE_ID_INFO::default();

    let lp_file_information = (&mut file_id_info as *mut FILE_ID_INFO).cast();
    const DW_BUFFER_SIZE: u32 = size_of::<FILE_ID_INFO>() as u32;

    let hfile = unsafe {
        CreateFileW(
            &lpfilename,
            GENERIC_READ.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?
    };

    let _ = unsafe {
        GetFileInformationByHandleEx(hfile, FileIdInfo, lp_file_information, DW_BUFFER_SIZE)
    };

    unsafe {
        let _ = CloseHandle(hfile);
    }

    Ok(FileInfo::new(
        u128::from_ne_bytes(file_id_info.FileId.Identifier),
        file_id_info.VolumeSerialNumber,
    ))
}
