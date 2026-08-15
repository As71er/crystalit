use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use thiserror::Error;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
    core::PWSTR,
};

#[derive(Error, Debug)]
pub enum WindowError {
    #[error("no foreground window")]
    NoForegroundWindow,
    #[error("failed to query executable path")]
    PathQuery(#[source] windows::core::Error),
    #[error("failed to retrieve process identifier for window")]
    ProcessIdUnavailable,
    #[error("failed to open process with PID {pid}")]
    OpenProcessFailed {
        pid: u32,
        #[source]
        cause: windows::core::Error,
    },
}

pub struct ProcessHandle(HANDLE);

impl ProcessHandle {
    pub fn open(pid: u32) -> Result<Self, WindowError> {
        let handle = unsafe {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                .map_err(|e| WindowError::OpenProcessFailed { pid, cause: e })?
        };
        Ok(Self(handle))
    }

    pub fn image_path(&self) -> Result<PathBuf, WindowError> {
        // It can be set to MAX_PATH value, for now it'll be 1024 as I read about the long paths
        // and if it's a case I should manage it soon
        let mut buffer = vec![0u16; 1024];
        let mut size = buffer.len() as u32;

        unsafe {
            QueryFullProcessImageNameW(
                self.0,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()), // single PWSTR that points
                &mut size,
            )
            .map_err(WindowError::PathQuery)?;
        }

        let os_str = OsString::from_wide(&buffer[..size as usize]);
        Ok(PathBuf::from(os_str))
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct WindowInfo {
    pid: u32,
    handle: HWND,
    path: PathBuf,
}

impl WindowInfo {
    pub fn new() -> Result<Self, WindowError> {
        let handle = unsafe { GetForegroundWindow() };
        Self::from_handle(handle)
    }

    pub fn from_handle(handle: HWND) -> Result<Self, WindowError> {
        if handle.is_invalid() {
            return Err(WindowError::NoForegroundWindow);
        }

        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(handle, Some(&mut pid));
        }

        if pid == 0 {
            return Err(WindowError::ProcessIdUnavailable);
        }

        let process = ProcessHandle::open(pid)?;
        let path = process.image_path()?;

        Ok(Self { pid, handle, path })
    }

    pub fn from_parts(pid: u32, handle: HWND, path: PathBuf) -> Self {
        Self { pid, handle, path }
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn handle(&self) -> HWND {
        self.handle
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}
