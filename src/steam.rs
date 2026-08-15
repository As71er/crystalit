use regex::Regex;
use std::{
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SteamParserError {
    #[error("failed to read file")]
    Io(#[from] std::io::Error),
    #[error("regex errorr")]
    Regex(#[from] regex::Error),
    #[error("failed to find an user in loginusers.vdf")]
    NoUserFound,
    #[error("found an invalid steam user ID format")]
    InvalidUserId,
}

// As for now it's suppossed that steam's main folder contains the data as this standard folder structure
// so any changes in the future may break this code tbh
// Additionally, this is so specific, that's why regex is being used instead of using a new dependency for now
pub struct Steam(PathBuf);

impl Steam {
    pub fn new<P: AsRef<Path>>(path: P) -> Self {
        Self(path.as_ref().to_path_buf())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn library_folders(&self) -> Result<Vec<PathBuf>, SteamParserError> {
        let vdf_path = self.0.join("steamapps").join("libraryfolders.vdf");
        let Ok(contents) = fs::read_to_string(&vdf_path) else {
            return Ok(vec![self.0.clone()]); // default
        };

        Self::parse_library(&contents)
    }

    fn parse_library(contents: &str) -> Result<Vec<PathBuf>, SteamParserError> {
        let path_re = Regex::new(r#""path"\s+"([^"]+)""#)?;
        let folders: Vec<PathBuf> = path_re
            .captures_iter(contents)
            .filter_map(|cap| cap.get(1))
            .map(|f| {
                let path_str = f.as_str().replace("\\\\", "\\"); // Windows path vdf file
                PathBuf::from(path_str)
            })
            .collect();

        Ok(folders)
    }

    pub fn app_name(&self, id: &str) -> Result<Option<String>, SteamParserError> {
        for library in self.library_folders()? {
            let manifest_path = library
                .join("steamapps")
                .join(format!("appmanifest_{id}.acf"));

            if let Ok(content) = fs::read_to_string(&manifest_path) {
                if let Some(name) = Self::parse_app_name(&content)? {
                    return Ok(Some(name));
                }
            }
        }

        Ok(None)
    }

    fn parse_app_name(content: &str) -> Result<Option<String>, SteamParserError> {
        let re = Regex::new(r#""installdir"\s+"([^"]+)""#)?; // It ensures to have a valid name with no special characters
        Ok(re.captures(content).map(|caps| caps[1].to_string()))
    }

    // supports offline mode
    pub fn find_most_recent_user_id(&self) -> Result<u64, SteamParserError> {
        let path = self.0.join("config").join("loginusers.vdf");
        let contents = fs::read_to_string(path)?;

        Self::parse_user_id(&contents)
    }

    fn parse_user_id(contents: &str) -> Result<u64, SteamParserError> {
        let block_re = Regex::new(r#""(\d{17})"\s*\{([^}]*)\}"#)?;
        let most_recent_re = Regex::new(r#""MostRecent"\s*"1""#)?;

        let mut most_recent_id = None;
        let mut first_id = None;

        for cap in block_re.captures_iter(&contents) {
            let id: String = cap[1].to_string();
            let block_content = &cap[2];

            if first_id.is_none() {
                first_id = Some(id.clone());
            }

            if most_recent_re.is_match(block_content) {
                most_recent_id = Some(id);
                break;
            }
        }

        let id: String = most_recent_id
            .or(first_id)
            .ok_or(SteamParserError::NoUserFound)?;

        id.parse::<u64>()
            .map_err(|_| SteamParserError::InvalidUserId)
    }

    // remote is the flag to step back (forward from iterator) and get the game id
    pub fn game_id_from<P: AsRef<Path>>(path: P) -> Option<String> {
        let components: Vec<_> = path.as_ref().components().collect();

        for (index, component) in components.iter().enumerate().rev() {
            if component.as_os_str() == "remote" {
                return components
                    .get(index + 1)
                    .map(|c| c.as_os_str().to_string_lossy().into_owned());
            }
        }

        None
    }

    pub fn screenshot_path(&self, id: u32) -> PathBuf {
        self.0
            .join("userdata")
            .join(id.to_string())
            .join("760")
            .join("remote")
    }

    pub fn thumbnail_paths(&self, screenshots_path: PathBuf) -> Option<Vec<PathBuf>> {
        let Ok(entries) = fs::read_dir(screenshots_path) else {
            return None;
        };

        Some(
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.path().join("screenshots").join("thumbnails"))
                .filter(|path| path.exists())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_library_folders() {
        let vdf = r#"
            "libraryfolders"
            {
                    "0"
                    {
                            "path"          "C:\\Program Files (x86)\\Steam"
                            "label"         ""
                            "totalsize"             "0"
                            "apps"
                            {
                                    "228980"                "601949554"
                                    "993090"                "183809856"
                            }
                    }
                    "1"
                    {
                            "path"          "D:\\SteamLibrary"
                            "totalsize"             "512092008448"
                            "apps"
                            {
                                    "292140"                "29641905028"
                                    "631510"                "12131169874"
                                    "2357570"               "76471608460"
                            }
                    }
            }
            "#;

        let dirs = Steam::parse_library(vdf).unwrap();

        assert_eq!(dirs.len(), 2);
        assert_eq!(dirs[0], PathBuf::from(r"C:\\Program Files (x86)\\Steam"));
        assert_eq!(dirs[1], PathBuf::from(r"D:\\SteamLibrary"));
    }

    #[test]
    fn parse_app_name() {
        let acf = r#"
            "AppState"
            {
                    "appid"         "631510"
                    "Universe"              "1"
                    "LauncherPath"          "C:\\Program Files (x86)\\Steam\\steam.exe"
                    "name"          "Devil May Cry HD Collection"
                    "installdir"            "Devil May Cry HD Collection"
                    "SizeOnDisk"            "12131169874"
                    "BytesToDownload"               "11896635872"
                    "BytesDownloaded"               "11896635872"
                    "SharedDepots"
                    {
                            "228986"                "228980"
                    }
                    "UserConfig"
                    {
                            "language"              "english"
                    }
            }
            "#;

        assert_eq!(
            Steam::parse_app_name(acf).unwrap(),
            Some("Devil May Cry HD Collection".to_string())
        );
    }

    #[test]
    fn parse_user_id() {
        let vdf_users = r#"
            "users"
            {
                    "76631110123456777"
                    {
                            "AccountName"           " Orion"
                            "PersonaName"           "Alnitak"
                            "RememberPassword"              "1"
                            "WantsOfflineMode"              "0"
                            "MostRecent"              "1"
                            "SkipOfflineModeWarning"                "0"
                            "AutoLogin"             "1"
                            "Timestamp"             "1786553275"
                    }
                    "76641320199431000"
                    {
                            "AccountName"           " Lynx"
                            "PersonaName"           "Koit"
                            "RememberPassword"              "0"
                            "WantsOfflineMode"              "1"
                            "SkipOfflineModeWarning"                "0"
                            "AutoLogin"             "0"
                            "Timestamp"             "1783841761"
                    }
            }
            "#;

        let most_recent_user_id: u64 = 76631110123456777;
        assert_eq!(
            Steam::parse_user_id(vdf_users).unwrap(),
            most_recent_user_id
        );

        let vdf_user = r#"
            "users"
            {
                    "76641320199431000"
                    {
                            "AccountName"           " Lynx"
                            "PersonaName"           "Koit"
                            "RememberPassword"              "0"
                            "WantsOfflineMode"              "1"
                            "SkipOfflineModeWarning"                "0"
                            "AutoLogin"             "0"
                            "Timestamp"             "1783841761"
                    }
            }
            "#;

        let user_id: u64 = 76641320199431000;
        assert_eq!(Steam::parse_user_id(vdf_user).unwrap(), user_id);
    }
}
