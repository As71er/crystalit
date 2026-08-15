use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Result, params};

use crate::models::{Folder, NewFolder};

pub struct FolderRepository<'a> {
    connection: &'a Connection,
}

impl<'a> FolderRepository<'a> {
    pub(crate) fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn create(&self, folder: &NewFolder) -> Result<i64> {
        self.connection.execute(
            "
            INSERT INTO Folders (path, is_paused, game_id)
            VALUES (?1, ?2, ?3)
            ",
            params![
                folder.path.to_string_lossy(),
                folder.is_paused,
                folder.game_id,
            ],
        )?;

        Ok(self.connection.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Option<Folder>> {
        self.connection
            .query_row(
                "
                SELECT id, path, is_paused, game_id
                FROM Folders WHERE id = ?1
                ",
                [id],
                Self::from_row,
            )
            .optional()
    }

    pub fn list(&self) -> Result<Vec<Folder>> {
        let mut statement = self.connection.prepare(
            "
            SELECT id, path, is_paused, game_id
            FROM Folders ORDER BY path
            ",
        )?;

        let rows = statement.query_map([], Self::from_row)?;

        rows.collect()
    }

    pub fn list_for_game(&self, game_id: i64) -> Result<Vec<Folder>> {
        let mut statement = self.connection.prepare(
            "
            SELECT id, path, is_paused, game_id
            FROM Folders WHERE game_id = ?1 ORDER BY path
            ",
        )?;

        let rows = statement.query_map([game_id], Self::from_row)?;

        rows.collect()
    }

    pub fn update_path<P: AsRef<Path>>(&self, id: i64, path: P) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Folders SET path = ?1 WHERE id = ?2
            ",
            params![path.as_ref().to_string_lossy(), id],
        )?;

        Ok(affected == 1)
    }

    pub fn assign_to_game(&self, id: i64, game_id: i64) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Folders SET game_id = ?1 WHERE id = ?2
            ",
            params![game_id, id],
        )?;

        Ok(affected == 1)
    }

    pub fn set_paused(&self, id: i64, paused: bool) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE Folders SET is_paused = ?1 WHERE id = ?2
            ",
            params![paused, id],
        )?;

        Ok(affected == 1)
    }

    pub fn delete(&self, id: i64) -> Result<bool> {
        let affected = self
            .connection
            .execute("DELETE FROM Folders WHERE id = ?1", [id])?;

        Ok(affected == 1)
    }

    fn from_row(row: &rusqlite::Row<'_>) -> Result<Folder> {
        Ok(Folder {
            id: row.get(0)?,
            path: PathBuf::from(row.get::<_, String>(1)?),
            is_paused: row.get(2)?,
            game_id: row.get(3)?,
        })
    }
}
