use std::{
    fs,
    path::{Path, PathBuf},
};

use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{capture::whitelist::ScreenshotWhitelist, image::ImageExtension};

const APP_NAME: &str = env!("CARGO_PKG_NAME");

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serde json error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("could not determine a valid directory for this app setup")]
    InvalidPath,
}

#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
pub struct ScreenshotsConfig {
    pub path: PathBuf,
    pub format: ImageExtension,
}

#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
pub struct ConfigData {
    #[serde(default)]
    pub whitelist: ScreenshotWhitelist,
    #[serde(default)]
    pub screenshots: ScreenshotsConfig,
}

// In-memory configuration with manual save
#[derive(Debug)]
pub struct Config {
    config_file: PathBuf,
    data: ConfigData,
}

impl Config {
    pub fn new() -> Result<Self, ConfigError> {
        let config_file = resolve_config_file()?;
        let data = load_or_default(&config_file)?;

        Ok(Self { config_file, data })
    }

    pub fn reload(&mut self) -> Result<(), ConfigError> {
        self.data = load_or_default(&self.config_file)?;

        Ok(())
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        write_config(&self.config_file, &self.data)
    }

    // Read-only
    pub fn data(&self) -> &ConfigData {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut ConfigData {
        &mut self.data
    }
}

fn resolve_config_file() -> Result<PathBuf, ConfigError> {
    let dirs = ProjectDirs::from("", "", APP_NAME).ok_or(ConfigError::InvalidPath)?;
    fs::create_dir_all(dirs.config_dir())?;
    Ok(dirs.config_dir().join("config.json"))
}

fn load_or_default(path: &Path) -> Result<ConfigData, ConfigError> {
    if path.exists() {
        let contents = fs::read_to_string(path)?;

        Ok(serde_json::from_str(&contents)?)
    } else {
        let data = default_data()?;
        write_config(path, &data)?;

        Ok(data)
    }
}

fn default_data() -> Result<ConfigData, ConfigError> {
    let user_dirs = UserDirs::new().ok_or(ConfigError::InvalidPath)?;
    let proj_dirs = ProjectDirs::from("", "", APP_NAME).ok_or(ConfigError::InvalidPath)?;

    let screenshots_path = match user_dirs.picture_dir() {
        Some(dir) => dir.join(APP_NAME),
        None => proj_dirs.data_dir().join("screenshots"), // fallback screenshots saving in data
    };
    fs::create_dir_all(&screenshots_path)?;

    Ok(ConfigData {
        screenshots: ScreenshotsConfig {
            path: screenshots_path,
            ..Default::default()
        },
        ..Default::default()
    })
}

fn write_config(path: &Path, data: &ConfigData) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(data)?;

    fs::write(path, json)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_config(config_file: PathBuf, data: ConfigData) -> Config {
        Config { config_file, data }
    }

    #[test]
    fn save_then_reload() {
        let dir = tempdir().unwrap();
        let config_file = dir.path().join("config.json");

        let mut config = test_config(config_file.clone(), ConfigData::default());
        config
            .data_mut()
            .whitelist
            .add(PathBuf::from("/some/game.exe"));
        config.data_mut().screenshots.path = PathBuf::from("/tmp/screenshots");

        config.save().unwrap();

        let mut reloaded = test_config(config_file, ConfigData::default());
        reloaded.reload().unwrap();

        assert_eq!(config.data(), reloaded.data());
    }
}
