use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc::{Sender, SyncSender},
    thread,
    time::Duration,
};

use notify_debouncer_full::{
    DebounceEventResult,
    notify::{self, RecursiveMode},
};
use thiserror::Error;

use crate::watcher::actor::Watcher;

pub mod actor;

#[derive(Debug, Error)]
pub enum WatchedFolderError {
    #[error("no parent component found: {0}")]
    NoParent(PathBuf),
}

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("folder with id {0} already exists")]
    DuplicateId(i64),

    #[error("folder with id {0} does not exists")]
    FolderNotFound(i64),
}

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("failed to send command")]
    ActorGone,

    #[error("watcher dropped the reply channel without responding")]
    NoReply,
}

#[derive(Debug, Error)]
pub enum HandleError {
    #[error(transparent)]
    Registry(#[from] RegistryError),

    #[error(transparent)]
    Command(#[from] CommandError),

    #[error("filesystem watcher failed")]
    Watch(#[from] notify::Error),
}

pub struct WatchedFolder {
    id: i64,
    path: PathBuf,
    ignored: HashSet<PathBuf>,
    ignored_cache: HashMap<PathBuf, bool>,
    is_tracking_paused: bool,
}

impl WatchedFolder {
    pub fn new<P: AsRef<Path>>(
        id: i64,
        path: P,
        ignored: HashSet<PathBuf>,
        is_tracking_paused: bool,
    ) -> Self {
        Self {
            id,
            path: path.as_ref().to_path_buf(),
            ignored,
            ignored_cache: HashMap::new(),
            is_tracking_paused,
        }
    }

    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_ignored(&mut self, path: &Path) -> Result<bool, WatchedFolderError> {
        let parent = path
            .parent()
            .ok_or_else(|| WatchedFolderError::NoParent(path.to_path_buf()))?;

        if let Some(&cached) = self.ignored_cache.get(parent) {
            return Ok(cached);
        };

        let result = path
            .ancestors()
            .skip(1)
            .take_while(|&node| node != self.path)
            .any(|ancestor| self.ignored.contains(ancestor));

        self.ignored_cache.insert(parent.to_path_buf(), result);

        Ok(result)
    }

    pub fn is_direct_child(&self, path: &Path) -> bool {
        path.parent() == Some(self.path.as_path())
    }
}

pub struct WatcherRegistry {
    folders: HashMap<i64, WatchedFolder>,
    root_index: HashMap<PathBuf, i64>,
    resolve_cache: HashMap<PathBuf, i64>,
}

impl WatcherRegistry {
    pub fn new() -> Self {
        Self {
            folders: HashMap::new(),
            root_index: HashMap::new(),
            resolve_cache: HashMap::new(),
        }
    }

    // it does not check for a subfolder from an already watched folder being added
    pub fn add(&mut self, folder: WatchedFolder) -> Result<(), RegistryError> {
        if self.folders.contains_key(&folder.id) {
            return Err(RegistryError::DuplicateId(folder.id));
        }

        let id = folder.id;
        let path = folder.path.clone();
        self.folders.insert(id, folder);
        self.root_index.insert(path, id);

        Ok(())
    }

    pub fn remove(&mut self, id: i64) -> Option<WatchedFolder> {
        let folder = self.folders.remove(&id)?;
        self.root_index.remove(&folder.path);

        self.resolve_cache.clear();

        Some(folder)
    }

    pub fn resolve(&mut self, path: &Path) -> Option<&mut WatchedFolder> {
        let id = self.resolve_id(path)?;
        self.folders.get_mut(&id)
    }

    fn resolve_id(&mut self, path: &Path) -> Option<i64> {
        let req_path = path.parent().unwrap_or(path);

        if let Some(&id) = self.resolve_cache.get(req_path) {
            return Some(id);
        }

        let id = path
            .ancestors()
            .find_map(|ancestor| self.root_index.get(ancestor).copied())?;

        self.resolve_cache.insert(req_path.to_path_buf(), id);

        Some(id)
    }

    // Resolves path to its owning folder and decides whether the event should be reported
    fn resolve_active(&mut self, path: &Path) -> Option<i64> {
        let folder = self.resolve(path)?;

        if folder.is_tracking_paused {
            return None;
        }

        match folder.is_ignored(path) {
            Ok(true) => None,
            Ok(false) => Some(folder.id()),
            Err(e) => {
                eprintln!("skipping malformed event path: {e}");
                None
            }
        }
    }

    fn with_folder_mut<F>(&mut self, id: i64, f: F) -> Result<(), RegistryError>
    where
        F: FnOnce(&mut WatchedFolder),
    {
        let Some(folder) = self.folders.get_mut(&id) else {
            return Err(RegistryError::FolderNotFound(id));
        };
        f(folder);

        Ok(())
    }

    // Expects a child from watched folder
    pub fn add_ignored<P: AsRef<Path>>(
        &mut self,
        id: i64,
        ignored_path: P,
    ) -> Result<(), RegistryError> {
        self.with_folder_mut(id, |f| {
            f.ignored.insert(ignored_path.as_ref().to_path_buf());
            f.ignored_cache.clear();
        })
    }

    pub fn remove_ignored(&mut self, id: i64, ignored_path: &Path) -> Result<(), RegistryError> {
        self.with_folder_mut(id, |f| {
            let removed = f.ignored.remove(ignored_path);

            if removed {
                f.ignored_cache.clear();
            }
        })
    }

    pub fn pause(&mut self, id: i64) -> Result<(), RegistryError> {
        self.with_folder_mut(id, |f| f.is_tracking_paused = true)
    }

    pub fn resume(&mut self, id: i64) -> Result<(), RegistryError> {
        self.with_folder_mut(id, |f| f.is_tracking_paused = false)
    }
}

pub enum Command {
    AddFolder(WatchedFolder, SyncSender<Result<(), HandleError>>),
    RemoveFolder(i64, SyncSender<Result<(), HandleError>>),
    Pause(i64, SyncSender<Result<(), RegistryError>>),
    Resume(i64, SyncSender<Result<(), RegistryError>>),
    AddIgnored(i64, PathBuf, SyncSender<Result<(), RegistryError>>),
    RemoveIgnored(i64, PathBuf, SyncSender<Result<(), RegistryError>>),
}

#[derive(Debug, Clone)]
pub enum WatcherEvent {
    FileCreated {
        src: PathBuf,
        folder_id: i64,
    },
    FileRemoved {
        src: PathBuf,
        folder_id: i64,
    },
    FileRenamed {
        from: PathBuf,
        to: PathBuf,
        folder_id: i64,
    },
    DirRenamed {
        from: PathBuf,
        to: PathBuf,
        folder_id: i64,
    },
}

pub enum Msg {
    FsEvent(DebounceEventResult),
    Command(Command),
    Shutdown,
}

/// client-facing "proxy" for the database
pub struct WatcherHandle {
    tx_command: Sender<Msg>,
    join_handle: Option<thread::JoinHandle<()>>,
}

impl WatcherHandle {
    pub fn spawn(
        initial_folders: Vec<WatchedFolder>,
        tx_events: Sender<Vec<WatcherEvent>>,
    ) -> Result<Self, HandleError> {
        let mut registry = WatcherRegistry::new();
        for folder in initial_folders {
            registry.add(folder)?;
        }

        let (tx, rx) = std::sync::mpsc::channel::<Msg>();
        let tx_fs = tx.clone();

        let mut debouncer = notify_debouncer_full::new_debouncer(
            Duration::from_millis(250),
            None,
            move |result| {
                let _ = tx_fs.send(Msg::FsEvent(result));
            },
        )?;

        for folder in registry.folders.values() {
            debouncer.watch(&folder.path, RecursiveMode::Recursive)?;
        }

        let watcher_loop = Watcher::new(registry, debouncer, rx, tx_events);

        let join_handle = thread::spawn(move || watcher_loop.run());

        Ok(Self {
            tx_command: tx,
            join_handle: Some(join_handle),
        })
    }

    fn call<T>(&self, build: impl FnOnce(SyncSender<T>) -> Command) -> Result<T, CommandError> {
        let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<T>(1);

        self.tx_command
            .send(Msg::Command(build(reply_tx)))
            .map_err(|_| CommandError::ActorGone)?;

        reply_rx.recv().map_err(|_| CommandError::NoReply)
    }

    pub fn add_folder(&self, folder: WatchedFolder) -> Result<(), HandleError> {
        self.call(|reply| Command::AddFolder(folder, reply))
            .map_err(HandleError::from)?
    }

    pub fn remove_folder(&self, id: i64) -> Result<(), HandleError> {
        self.call(|reply| Command::RemoveFolder(id, reply))?
            .map_err(HandleError::from)
    }

    pub fn pause(&self, id: i64) -> Result<(), HandleError> {
        self.call(|reply| Command::Pause(id, reply))?
            .map_err(HandleError::from)
    }

    pub fn resume(&self, id: i64) -> Result<(), HandleError> {
        self.call(|reply| Command::Resume(id, reply))?
            .map_err(HandleError::from)
    }

    pub fn add_ignored_folder<P: AsRef<Path>>(&self, id: i64, path: P) -> Result<(), HandleError> {
        self.call(|reply| Command::AddIgnored(id, path.as_ref().to_path_buf(), reply))?
            .map_err(HandleError::from)
    }

    pub fn remove_ignored_folder<P: AsRef<Path>>(
        &self,
        id: i64,
        path: P,
    ) -> Result<(), HandleError> {
        self.call(|reply| Command::RemoveIgnored(id, path.as_ref().to_path_buf(), reply))?
            .map_err(HandleError::from)
    }
}

impl Drop for WatcherHandle {
    fn drop(&mut self) {
        let _ = self.tx_command.send(Msg::Shutdown);
        if let Some(handle) = self.join_handle.take() {
            if let Err(panic_payload) = handle.join() {
                eprintln!("watcher loop thread panicked: {:?}", panic_payload);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(id: i64, path: &str) -> WatchedFolder {
        WatchedFolder::new(id, PathBuf::from(path), HashSet::new(), false)
    }

    #[test]
    fn resolve_finds_watched_folder_for_nested_path() {
        let mut registry = WatcherRegistry::new();
        registry.add(folder(1, "/watched")).unwrap();

        let deep_path = Path::new("/watched/sub/dir/file.png");

        assert_eq!(registry.resolve_active(deep_path), Some(1));
    }

    #[test]
    fn resolve_folder_for_ignored_subpath() {
        let mut registry = WatcherRegistry::new();
        registry.add(folder(1, "/watched")).unwrap();
        registry
            .add_ignored(1, PathBuf::from("/watched/thumbnails"))
            .unwrap();

        let ignored_path = Path::new("/watched/thumbnails/20160409.png");

        assert_eq!(registry.resolve_active(ignored_path), None);
    }

    #[test]
    fn remove_ignored_folder_restores_visibility() {
        let mut registry = WatcherRegistry::new();
        registry.add(folder(1, "/watched")).unwrap();
        registry
            .add_ignored(1, PathBuf::from("/watched/project"))
            .unwrap();

        let path = Path::new("/watched/project/kizuna.jpg");
        assert_eq!(registry.resolve_active(path), None);

        registry
            .remove_ignored(1, Path::new("/watched/project"))
            .unwrap();

        assert_eq!(registry.resolve_active(path), Some(1));
    }
}
