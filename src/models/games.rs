use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Game {
    pub id: i64,
    pub name: String,
    pub launch_type: GameLaunchType,
}

#[derive(Debug, Clone)]
pub enum GameLaunchType {
    Platform(PlatformGame),
    Executable(DirectGame),
    Custom, // user created, but allows the user to use its own utility for captures
    Default,
}

#[derive(Debug, Clone)]
pub struct PlatformGame {
    pub platform_id: i64,
    pub platform_game_id: String,
}

#[derive(Debug, Clone)]
pub struct DirectGame {
    pub exec_path: PathBuf,
}

#[derive(Debug, Clone)]
pub enum NewGame {
    Platform {
        name: String,
        platform_id: i64,
        platform_game_id: String,
    },
    Executable {
        name: String,
        exec_path: PathBuf,
    },
    Custom {
        name: String,
    },
}
