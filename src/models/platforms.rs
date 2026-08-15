use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Platform {
    pub id: i64,
    pub name: String,
    pub screenshots_path: PathBuf,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct NewPlatform {
    pub name: String,
    pub screenshots_path: PathBuf,
    pub config: serde_json::Value,
}
