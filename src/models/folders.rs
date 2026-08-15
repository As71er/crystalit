use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Folder {
    pub id: i64,
    pub path: PathBuf,
    pub is_paused: bool,
    pub game_id: i64,
}

#[derive(Debug, Clone)]
pub struct NewFolder {
    pub path: PathBuf,
    pub game_id: i64,
    pub is_paused: bool,
}

#[derive(Debug, Clone)]
pub struct IgnoredFolder {
    pub id: i64,
    pub ignored_folder_path: PathBuf,
    pub folder_id: i64,
}

#[derive(Debug, Clone)]
pub struct NewIgnoredFolder {
    pub ignored_folder_path: PathBuf,
    pub folder_id: i64,
}
