use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender},
};

use notify_debouncer_full::{
    DebouncedEvent, Debouncer, RecommendedCache,
    notify::{self, EventKind, RecommendedWatcher, RecursiveMode, event::ModifyKind},
};

use crate::watcher::{Command, HandleError, Msg, RegistryError, WatcherEvent, WatcherRegistry};

pub(super) struct Watcher {
    registry: WatcherRegistry,
    debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
    rx: Receiver<Msg>,
    tx: Sender<Vec<WatcherEvent>>,
}

impl Watcher {
    pub(super) fn new(
        registry: WatcherRegistry,
        debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
        rx: Receiver<Msg>,
        tx: Sender<Vec<WatcherEvent>>,
    ) -> Self {
        Self {
            registry,
            debouncer,
            rx,
            tx,
        }
    }

    pub(super) fn run(mut self) {
        while let Ok(msg) = self.rx.recv() {
            match msg {
                Msg::FsEvent(Ok(events)) => {
                    let event_buffer = self.debounced(events);
                    if !event_buffer.is_empty() {
                        let _ = self.tx.send(event_buffer);
                    }
                }
                Msg::FsEvent(Err(errors)) => {
                    for e in errors {
                        println!("watch error: {:?}", e);
                    }
                }
                Msg::Command(cmd) => self.command(cmd),
                Msg::Shutdown => break,
            }
        }
    }

    fn command(&mut self, cmd: Command) {
        match cmd {
            Command::AddFolder(folder, reply) => {
                let path = folder.path.clone();
                let id = folder.id;

                let result = self
                    .registry
                    .add(folder)
                    .map_err(HandleError::from)
                    .and_then(|_| {
                        self.debouncer
                            .watch(&path, RecursiveMode::Recursive)
                            .map_err(HandleError::from)
                            .inspect_err(|_| {
                                let _ = self.registry.remove(id);
                            })
                    });

                let _ = reply.send(result);
            }
            Command::RemoveFolder(id, reply) => {
                let result = match self.registry.remove(id) {
                    Some(folder) => self
                        .debouncer
                        .unwatch(&folder.path)
                        .map_err(HandleError::from),
                    None => Err(HandleError::from(RegistryError::FolderNotFound(id))),
                };
                let _ = reply.send(result);
            }
            Command::Pause(id, reply) => {
                let _ = reply.send(self.registry.pause(id));
            }
            Command::Resume(id, reply) => {
                let _ = reply.send(self.registry.resume(id));
            }
            Command::AddIgnored(id, ignored_path, reply) => {
                let _ = reply.send(self.registry.add_ignored(id, ignored_path));
            }
            Command::RemoveIgnored(id, ignored_path, reply) => {
                let _ = reply.send(self.registry.remove_ignored(id, &ignored_path));
            }
        }
    }

    fn debounced(&mut self, events: Vec<DebouncedEvent>) -> Vec<WatcherEvent> {
        let mut out = Vec::new();

        for debounced_event in events {
            match debounced_event.event.kind {
                EventKind::Create(_) => self.handle_created(&mut out, &debounced_event.paths),
                EventKind::Remove(_) => self.handle_removed(&mut out, &debounced_event.paths),
                EventKind::Modify(ModifyKind::Name(notify::event::RenameMode::Both)) => {
                    self.handle_renamed(&mut out, &debounced_event.paths)
                }
                _ => {}
            }
        }

        out
    }

    fn handle_created(&mut self, event_buffer: &mut Vec<WatcherEvent>, paths: &[PathBuf]) {
        for path in paths {
            if path.is_dir() {
                continue;
            }

            let Some(folder_id) = self.registry.resolve_active(path) else {
                continue;
            };

            event_buffer.push(WatcherEvent::FileCreated {
                src: path.clone(),
                folder_id,
            });
        }
    }

    fn handle_removed(&mut self, event_buffer: &mut Vec<WatcherEvent>, paths: &[PathBuf]) {
        for path in paths {
            let Some(folder_id) = self.registry.resolve_active(path) else {
                continue;
            };

            event_buffer.push(WatcherEvent::FileRemoved {
                src: path.clone(),
                folder_id,
            });
        }
    }

    fn handle_renamed(&mut self, event_buffer: &mut Vec<WatcherEvent>, paths: &[PathBuf]) {
        let [old, new] = paths else { return };

        if self.registry.resolve_active(old).is_none() {
            return;
        }

        let Some(folder_id) = self.registry.resolve_active(new) else {
            return;
        };

        if new.is_dir()
            && self
                .registry
                .resolve(new)
                .is_some_and(|f| f.is_direct_child(new))
        {
            event_buffer.push(WatcherEvent::DirRenamed {
                from: old.clone(),
                to: new.clone(),
                folder_id,
            });

            return;
        }

        event_buffer.push(WatcherEvent::FileRenamed {
            from: old.clone(),
            to: new.clone(),
            folder_id,
        });
    }
}
