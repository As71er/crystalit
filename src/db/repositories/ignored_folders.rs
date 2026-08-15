use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Result, params};

use crate::models::{IgnoredFolder, NewIgnoredFolder};

pub struct IgnoredFolderRepository<'a> {
    connection: &'a Connection,
}

impl<'a> IgnoredFolderRepository<'a> {
    pub(crate) fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    pub fn create(&self, ignored: &NewIgnoredFolder) -> Result<i64> {
        self.connection.execute(
            "
            INSERT INTO IgnoredFolders (ignored_folder_path, folder_id)
            VALUES (?1, ?2)
            ",
            params![
                ignored.ignored_folder_path.to_string_lossy(),
                ignored.folder_id,
            ],
        )?;

        Ok(self.connection.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Option<IgnoredFolder>> {
        self.connection
            .query_row(
                "
                SELECT id, ignored_folder_path, folder_id
                FROM IgnoredFolders WHERE id = ?1
                ",
                [id],
                Self::from_row,
            )
            .optional()
    }

    pub fn list_for_folder(&self, folder_id: i64) -> Result<Vec<IgnoredFolder>> {
        let mut statement = self.connection.prepare(
            "
            SELECT id, ignored_folder_path, folder_id
            FROM IgnoredFolders WHERE folder_id = ?1
            ORDER BY ignored_folder_path
            ",
        )?;

        let rows = statement.query_map([folder_id], Self::from_row)?;

        rows.collect()
    }

    pub fn list_for_game(&self, game_id: i64) -> Result<Vec<IgnoredFolder>> {
        let mut statement = self.connection.prepare(
            "
            SELECT i.id, i.ignored_folder_path, i.folder_id
            FROM IgnoredFolders i
            JOIN Folders f ON f.id = i.folder_id
            WHERE f.game_id = ?1 ORDER BY i.ignored_folder_path
            ",
        )?;

        let rows = statement.query_map([game_id], Self::from_row)?;

        rows.collect()
    }

    pub fn update_path<P: AsRef<Path>>(&self, id: i64, path: P) -> Result<bool> {
        let affected = self.connection.execute(
            "
            UPDATE IgnoredFolders
            SET ignored_folder_path = ?1
            WHERE id = ?2
            ",
            params![path.as_ref().to_string_lossy(), id],
        )?;

        Ok(affected == 1)
    }

    pub fn delete(&self, id: i64) -> Result<bool> {
        let affected = self
            .connection
            .execute("DELETE FROM IgnoredFolders WHERE id = ?1", [id])?;

        Ok(affected == 1)
    }

    fn from_row(row: &rusqlite::Row<'_>) -> Result<IgnoredFolder> {
        Ok(IgnoredFolder {
            id: row.get(0)?,
            ignored_folder_path: PathBuf::from(row.get::<_, String>(1)?),
            folder_id: row.get(2)?,
        })
    }
}
