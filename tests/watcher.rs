use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
    time::Duration,
};

use crystalit::watcher::{WatchedFolder, WatcherEvent, WatcherHandle};
use tempfile::tempdir;

const EVENT_TIMEOUT: Duration = Duration::from_secs(2);
const WATCH_SETTLE: Duration = Duration::from_millis(300);

#[test]
fn create_produces_file_created() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let (_handle, rx) = spawn_watcher(&root, HashSet::new());

    let target = root.join("kizuna.jpg");
    std::fs::write(&target, b"lay your hands on me bytes").expect("write file");

    let events = drain(&rx, EVENT_TIMEOUT);

    assert!(
        events.iter().any(|e| matches!(
            e,
            WatcherEvent::FileCreated { src, folder_id } if src == &target && *folder_id == 1
        )),
        "expected FileCreated for {target:?}, got: {events:#?}"
    );
}

#[test]
fn rename_produces_file_renamed() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let ignored = HashSet::new();
    let (_handle, rx) = spawn_watcher(&root, ignored);

    let original = root.join("kizuna.jpg");
    std::fs::write(
        &original,
        b"down a path filled with rustling summer grass, we ran with abandon bytes",
    )
    .expect("write file");
    drain(&rx, EVENT_TIMEOUT); // Avoids paying attention to FileCreated

    let renamed = root.join("renamed.jpg");
    std::fs::rename(&original, &renamed).expect("rename file");

    let events = drain(&rx, EVENT_TIMEOUT);

    assert!(
        events.iter().any(|e| matches!(
            e,
            WatcherEvent::FileRenamed { from, to, folder_id }
                if from == &original && to == &renamed && *folder_id == 1
        )),
        "expected FileRenamed {original:?} -> {renamed:?}, got: {events:#?}"
    );
}

#[test]
fn remove_produces_file_removed() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let ignored = HashSet::new();
    let (_handle, rx) = spawn_watcher(&root, ignored);

    let target = root.join("kizuna.jpg");
    std::fs::write(&target, b"I want to hold this pain dear bytes").expect("write file");
    drain(&rx, EVENT_TIMEOUT); // Avoids paying attention to FileCreated

    std::fs::remove_file(&target).expect("remove file");

    let events = drain(&rx, EVENT_TIMEOUT);

    assert!(
        events.iter().any(|e| matches!(
            e,
            WatcherEvent::FileRemoved { src, folder_id } if src == &target && *folder_id == 1
        )),
        "expected FileRemoved for {target:?}, got: {events:#?}"
    );
}

#[test]
fn ignored_subfolder_is_not_reported() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let ignored_dir = root.join("thumbnails");
    std::fs::create_dir_all(&ignored_dir).expect("mkdir");

    let mut ignored = HashSet::new();
    ignored.insert(ignored_dir.clone());

    let (_handle, rx) = spawn_watcher(&root, ignored);

    let target = ignored_dir.join("thumb.jpg");
    std::fs::write(&target, b"thumb bytes").expect("write file");

    let events = drain(&rx, EVENT_TIMEOUT);

    assert!(
        events.is_empty(),
        "expected no events for ignored path {target:?}, got: {events:#?}"
    );
}

fn spawn_watcher(
    root: &Path,
    ignored: HashSet<PathBuf>,
) -> (WatcherHandle, Receiver<Vec<WatcherEvent>>) {
    let watched = WatchedFolder::new(1, root.to_path_buf(), ignored, false);
    let (tx, rx) = std::sync::mpsc::channel();

    let handle = WatcherHandle::spawn(vec![watched], tx).expect("failed to start watcher");

    std::thread::sleep(WATCH_SETTLE);

    (handle, rx)
}

fn drain(rx: &Receiver<Vec<WatcherEvent>>, timeout: Duration) -> Vec<WatcherEvent> {
    let mut all = Vec::new();
    loop {
        match rx.recv_timeout(timeout) {
            Ok(batch) => all.extend(batch),
            Err(_) => break,
        }
    }
    all
}
