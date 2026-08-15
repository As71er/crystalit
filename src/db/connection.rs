use std::path::Path;

use rusqlite::{Connection, Result, config::DbConfig};

use crate::db::repositories::{
    FolderRepository, GameRepository, IgnoredFolderRepository, PlatformRepository,
};

const SCHEMA: &str = include_str!("../../schema.sql");

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let connection = Connection::open(path)?;

        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, true)?;

        connection.execute_batch(SCHEMA)?;

        Ok(Self { connection })
    }

    pub fn open_in_memory() -> Result<Self> {
        let connection = Connection::open_in_memory()?;

        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, true)?;

        connection.execute_batch(SCHEMA)?;

        Ok(Self { connection })
    }

    pub fn platforms(&self) -> PlatformRepository<'_> {
        PlatformRepository::new(&self.connection)
    }

    pub fn games(&self) -> GameRepository<'_> {
        GameRepository::new(&self.connection)
    }

    pub fn folders(&self) -> FolderRepository<'_> {
        FolderRepository::new(&self.connection)
    }

    pub fn ignored_folders(&self) -> IgnoredFolderRepository<'_> {
        IgnoredFolderRepository::new(&self.connection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_schema_in_memory() {
        Database::open_in_memory().unwrap();
    }
}
