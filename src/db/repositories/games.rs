use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Result, params};

use crate::models::{DirectGame, Game, GameLaunchType, NewGame, PlatformGame};

pub struct GameRepository<'a> {
    connection: &'a Connection,
}

impl<'a> GameRepository<'a> {
    pub(crate) fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn create(&self, game: &NewGame) -> rusqlite::Result<i64> {
        match game {
            NewGame::Platform {
                name,
                platform_id,
                platform_game_id,
            } => {
                self.connection.execute(
                    "
                    INSERT INTO Games (name, platform_game_id, platform_id, is_default)
                    VALUES (?1, ?2, ?3, 0)
                    ",
                    rusqlite::params![name, platform_game_id, platform_id,],
                )?;
            }

            NewGame::Executable { name, exec_path } => {
                self.connection.execute(
                    "
                    INSERT INTO Games (name, exec_path, is_default)
                    VALUES (?1, ?2, 0)
                    ",
                    rusqlite::params![name, exec_path.to_string_lossy(),],
                )?;
            }

            NewGame::Custom { name } => {
                self.connection.execute(
                    "
                    INSERT INTO Games (name, is_default)
                    VALUES (?1, 0)
                    ",
                    rusqlite::params![name,],
                )?;
            }
        }

        Ok(self.connection.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Option<Game>> {
        self.connection
            .query_row(
                "
                SELECT id, name, exec_path, platform_game_id, platform_id, is_default
                FROM Games WHERE id = ?1
                ",
                [id],
                Self::from_row,
            )
            .optional()
    }

    pub fn get_by_path<P: AsRef<Path>>(&self, exec_path: P) -> Result<Option<Game>> {
        self.connection
            .query_row(
                "SELECT id, name, exec_path, platform_game_id, platform_id, is_default FROM Games WHERE exec_path = ?1",
                [exec_path.as_ref().to_string_lossy()],
                Self::from_row,
            )
            .optional()
    }

    pub fn list(&self) -> Result<Vec<Game>> {
        let mut statement = self.connection.prepare(
            "
            SELECT id, name, exec_path, platform_game_id, platform_id, is_default
            FROM Games
            ORDER BY name
            ",
        )?;

        let rows = statement.query_map([], Self::from_row)?;

        rows.collect()
    }

    pub fn set_to_platform_type(
        &self,
        id: i64,
        platform_id: i64,
        platform_game_id: &str,
    ) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Games
            SET exec_path = NULL, platform_id = ?1, platform_game_id = ?2
            WHERE id = ?3 AND is_default = 0
            ",
            params![platform_id, platform_game_id, id,],
        )?;

        Ok(affected == 1)
    }

    pub fn set_to_executable_type<P: AsRef<Path>>(&self, id: i64, exec_path: P) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Games
            SET exec_path = ?1, platform_id = NULL, platform_game_id = NULL
            WHERE id = ?2 AND is_default = 0
            ",
            params![exec_path.as_ref().to_string_lossy(), id,],
        )?;

        Ok(affected == 1)
    }

    pub fn set_to_custom_type(&self, id: i64) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Games
            SET exec_path = NULL,platform_id = NULL, platform_game_id = NULL
            WHERE id = ?1 AND is_default = 0
            ",
            [id],
        )?;

        Ok(affected == 1)
    }

    pub fn rename(&self, id: i64, name: &str) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Games SET name = ?1 WHERE id = ?2 AND is_default = 0
            ",
            params![name, id],
        )?;

        Ok(affected == 1)
    }

    pub fn delete(&self, id: i64) -> Result<bool> {
        let affected = self.connection.execute(
            "
            DELETE FROM Games WHERE id = ?1 AND is_default = 0
            ",
            [id],
        )?;

        Ok(affected == 1)
    }

    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
        let id: i64 = row.get(0)?;
        let name: String = row.get(1)?;
        let exec_path: Option<String> = row.get(2)?;
        let platform_game_id: Option<String> = row.get(3)?;
        let platform_id: Option<i64> = row.get(4)?;
        let is_default: bool = row.get(5)?;

        let launch_type = match (is_default, platform_id, platform_game_id, exec_path) {
            (true, None, None, None) => GameLaunchType::Default,

            (false, Some(platform_id), Some(platform_game_id), None) => {
                GameLaunchType::Platform(PlatformGame {
                    platform_id,
                    platform_game_id,
                })
            }

            (false, None, None, Some(exec_path)) => GameLaunchType::Executable(DirectGame {
                exec_path: PathBuf::from(exec_path),
            }),

            (false, None, None, None) => GameLaunchType::Custom,

            _ => return Err(rusqlite::Error::InvalidQuery),
        };

        Ok(Game {
            id,
            name,
            launch_type,
        })
    }
}
