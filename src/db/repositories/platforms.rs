use rusqlite::{Connection, OptionalExtension, Result, params};

use serde_json::Value;
use std::path::PathBuf;

use crate::models::{NewPlatform, Platform};

pub struct PlatformRepository<'a> {
    connection: &'a Connection,
}

impl<'a> PlatformRepository<'a> {
    pub(crate) fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn create(&self, platform: &NewPlatform) -> Result<i64> {
        let config =
            serde_json::to_string(&platform.config).map_err(|_| rusqlite::Error::InvalidQuery)?;

        self.connection.execute(
            "
            INSERT INTO Platforms (name, screenshots_path, config)
            VALUES (?1, ?2, ?3)
            ",
            params![
                platform.name,
                platform.screenshots_path.to_string_lossy(),
                config,
            ],
        )?;

        Ok(self.connection.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Option<Platform>> {
        self.connection
            .query_row(
                "
                SELECT id, name, screenshots_path, config
                FROM Platforms WHERE id = ?1
                ",
                [id],
                Self::from_row,
            )
            .optional()
    }

    pub fn list(&self) -> Result<Vec<Platform>> {
        let mut statement = self.connection.prepare(
            "
            SELECT id, name, screenshots_path, config
            FROM Platforms ORDER BY name
            ",
        )?;

        let rows = statement.query_map([], Self::from_row)?;

        rows.collect()
    }

    pub fn update(&self, platform: &Platform) -> Result<bool> {
        let config =
            serde_json::to_string(&platform.config).map_err(|_| rusqlite::Error::InvalidQuery)?;

        let affected = self.connection.execute(
            "
            UPDATE Platforms
            SET name = ?1, screenshots_path = ?2, config = ?3
            WHERE id = ?4
            ",
            params![
                platform.name,
                platform.screenshots_path.to_string_lossy(),
                config,
                platform.id,
            ],
        )?;

        Ok(affected == 1)
    }

    pub fn update_config(&self, id: i64, config: &Value) -> Result<bool> {
        let config = serde_json::to_string(config).map_err(|_| rusqlite::Error::InvalidQuery)?;

        let affected = self.connection.execute(
            "
            UPDATE Platforms SET config = ?1 WHERE id = ?2
            ",
            params![config, id],
        )?;

        Ok(affected == 1)
    }

    pub fn delete(&self, id: i64) -> Result<bool> {
        let affected = self
            .connection
            .execute("DELETE FROM Platforms WHERE id = ?1", [id])?;

        Ok(affected == 1)
    }

    fn from_row(row: &rusqlite::Row<'_>) -> Result<Platform> {
        let config: String = row.get(3)?;

        let config = serde_json::from_str(&config).map_err(|_| rusqlite::Error::InvalidQuery)?;

        Ok(Platform {
            id: row.get(0)?,
            name: row.get(1)?,
            screenshots_path: PathBuf::from(row.get::<_, String>(2)?),
            config,
        })
    }
}
