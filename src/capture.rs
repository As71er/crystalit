pub mod device;
pub mod snapshot;
pub mod whitelist;
pub mod window;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, TryLockError},
};

use thiserror::Error;

use crate::{
    capture::whitelist::ScreenshotWhitelist,
    db::connection::Database,
    models::{Game, NewGame},
};

#[derive(Debug, Error)]
pub enum ScreenshotError {
    #[error("failed to identify the focused window")]
    Window(#[from] window::WindowError),
    #[error("device error")]
    Device(#[from] device::DeviceError),
    #[error("capture error")]
    Capture(#[from] device::CaptureError),
    #[error("frame capture/processing error")]
    Snapshot(#[from] snapshot::SnapshotError),
    #[error("failed to save screenshot")]
    Image(#[from] image::ImageError),
    #[error("database error while resolving screenshot folder")]
    Database(#[from] rusqlite::Error),
    #[error("unexpected error while capturing frame")]
    Unexpected,
}

pub enum ScreenshotResult {
    Saved(PathBuf),
    NotAllowedTarget,
    Busy,
}

pub struct Screenshot {
    // In theory this would lock the device even in the same thread (it's planned to just have one calling it anyway)
    device: Mutex<device::D3DCaptureDevice>,
    db: Arc<Database>,
}

impl<'a> Screenshot {
    pub fn new(db: Arc<Database>) -> Result<Self, ScreenshotError> {
        let device = device::D3DCaptureDevice::new()?;
        Ok(Self {
            device: Mutex::new(device),
            db,
        })
    }

    pub fn take(
        &self,
        whitelist: &ScreenshotWhitelist,
        screenshots_root: &Path,
        format: &str,
    ) -> Result<ScreenshotResult, ScreenshotError> {
        let window = window::WindowInfo::new()?;

        if !whitelist.contains(window.path()) {
            return Ok(ScreenshotResult::NotAllowedTarget);
        }

        let guard_dev = match self.device.try_lock() {
            Ok(guard) => guard,
            // It's not technically an error so this just must be handled in the caller
            Err(TryLockError::WouldBlock) => return Ok(ScreenshotResult::Busy),
            Err(TryLockError::Poisoned(_)) => return Err(ScreenshotError::Unexpected),
        };

        let session =
            device::CaptureSession::for_window(window.handle(), guard_dev.winrt_device())?;
        let frame = snapshot::CaptureFrame::capture(session.session(), session.frame_pool())?;
        let raw = frame.into_raw_frame(guard_dev.device(), guard_dev.context())?;

        drop(guard_dev);

        let save_path = resolve_save_path(&self.db, window.path(), screenshots_root, format)?;
        save_frame(&raw, &save_path)?;

        Ok(ScreenshotResult::Saved(save_path))
    }
}

fn resolve_save_path(
    db: &Database,
    exec_path: &Path,
    screenshots_root: &Path,
    format: &str,
) -> Result<PathBuf, ScreenshotError> {
    let game: Game = match db.games().get_by_path(exec_path)? {
        Some(game) => game,
        None => {
            let name = exec_path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Unknown".to_string());

            let new_game = NewGame::Executable {
                name,
                exec_path: exec_path.to_path_buf(),
            };

            let id = db.games().create(&new_game)?;
            db.games()
                .get(id)?
                .expect("just-created game row must exist")
        }
    };

    let folder = screenshots_root.join(game.name);
    let filename = format!(
        "{}.{format}",
        chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")
    );

    Ok(folder.join(filename))
}

fn save_frame(frame: &snapshot::RawFrame, path: &Path) -> Result<(), ScreenshotError> {
    image::save_buffer(
        path,
        &frame.data,
        frame.width,
        frame.height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(ScreenshotError::Image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn create_new_game_first_capture() {
        let db = Database::open_in_memory().unwrap();
        let exec_path = PathBuf::from(r"C:\\Games\\NFSMW2005\\speed.exe");
        let root = PathBuf::from(r"C:\\Screenshots");

        let save_path = resolve_save_path(&db, &exec_path, &root, "png").unwrap();
        let screenshot_game_path = root.join("speed");

        assert!(save_path.starts_with(screenshot_game_path));
        assert_eq!(save_path.extension().unwrap(), "png");

        let game = db.games().get_by_path(&exec_path).unwrap();

        assert!(game.is_some());
        assert_eq!(game.unwrap().name, "speed");
    }

    #[test]
    fn reuse_existing_game_second_capture() {
        let db = Database::open_in_memory().unwrap();
        let exec_path = PathBuf::from(r"C:\\Games\\NFSMW2005\\speed.exe");
        let root = PathBuf::from(r"C:\\Screenshots");

        let first = resolve_save_path(&db, &exec_path, &root, "png").unwrap();
        let second = resolve_save_path(&db, &exec_path, &root, "png").unwrap();

        assert_eq!(first.parent(), second.parent());
    }
}
