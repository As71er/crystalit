use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

// configuration whitelist's representation in memory
#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Eq, Clone)]
pub struct ScreenshotWhitelist {
    #[serde(default, rename = "executables")]
    paths: HashSet<PathBuf>,
}

impl ScreenshotWhitelist {
    pub fn new() -> Self {
        Self {
            paths: HashSet::new(),
        }
    }

    pub fn contains<P: AsRef<Path>>(&self, path: P) -> bool {
        self.paths.contains(path.as_ref())
    }

    pub fn add<P: AsRef<Path>>(&mut self, path: P) -> bool {
        self.paths.insert(path.as_ref().to_path_buf())
    }

    pub fn remove<P: AsRef<Path>>(&mut self, path: P) -> bool {
        self.paths.remove(path.as_ref())
    }

    pub fn as_set(&self) -> &HashSet<PathBuf> {
        &self.paths
    }
}
