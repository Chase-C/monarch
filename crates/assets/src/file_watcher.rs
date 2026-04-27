use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};
use notify::Watcher;

use crate::event::{AssetEvent, ReaderId};
use crate::id::AssetId;
use crate::manager::AssetManager;
use crate::storage::{FileData, StorageRef};

/// Result of a background read + hash operation.
struct ReadHashResult {
    path: PathBuf,
    hash: [u8; 32],
    bytes: Arc<Vec<u8>>,
}

pub struct FileWatcher {
    /// Reverse index: canonical path → asset IDs referencing that path.
    index: HashMap<PathBuf, Vec<AssetId>>,
    /// Event reader for StorageRef lifecycle events.
    storage_reader: ReaderId,
    /// OS file watcher instance.
    watcher: notify::RecommendedWatcher,
    /// Receiving end of notify's event channel.
    notify_rx: Receiver<notify::Result<notify::Event>>,
    /// Directories already being watched.
    watched_dirs: HashSet<PathBuf>,
    /// Sender for dispatching read+hash jobs to the background pool.
    job_tx: Sender<PathBuf>,
    /// Receiver for completed read+hash results.
    result_rx: Receiver<ReadHashResult>,
    /// Paths currently being read (dedup in-flight jobs).
    in_flight: HashSet<PathBuf>,
    /// Paths that received an OS notification while a read was
    /// already in-flight.
    dirty_while_in_flight: HashSet<PathBuf>,
}

impl FileWatcher {
    pub fn new(assets: &AssetManager) -> Self {
        let storage_reader = assets.register_reader::<StorageRef>();

        let (notify_tx, notify_rx) = crossbeam_channel::unbounded();
        let watcher = notify::recommended_watcher(move |res| {
            let _ = notify_tx.send(res);
        })
        .expect("Failed to create file watcher");

        let (job_tx, job_rx) = crossbeam_channel::unbounded::<PathBuf>();
        let (result_tx, result_rx) = crossbeam_channel::unbounded::<ReadHashResult>();

        // Spawn background reader threads.
        let num_threads = std::thread::available_parallelism()
            .map(|n| n.get().min(4).max(2))
            .unwrap_or(2);

        for _ in 0..num_threads {
            let rx = job_rx.clone();
            let tx = result_tx.clone();
            std::thread::spawn(move || {
                while let Ok(path) = rx.recv() {
                    match std::fs::read(&path) {
                        Ok(bytes) => {
                            let hash = blake3::hash(&bytes);
                            let _ = tx.send(ReadHashResult {
                                path,
                                hash: *hash.as_bytes(),
                                bytes: Arc::new(bytes),
                            });
                        },
                        Err(e) => {
                            log::warn!("FileWatcher: failed to read {}: {}", path.display(), e);
                        },
                    }
                }
            });
        }

        Self {
            index: HashMap::new(),
            storage_reader,
            watcher,
            notify_rx,
            watched_dirs: HashSet::new(),
            job_tx,
            result_rx,
            in_flight: HashSet::new(),
            dirty_while_in_flight: HashSet::new(),
        }
    }

    /// Call once per frame. Non-blocking on the main thread.
    pub fn poll(
        &mut self,
        assets: &AssetManager,
        file_data: &mut FileData,
    ) {
        // --- Phase 1: Update index from StorageRef lifecycle events ---
        for (id, event) in assets.read_events::<StorageRef>(self.storage_reader) {
            match event {
                AssetEvent::Created | AssetEvent::Recreated => {
                    let Some(sr) = assets.get::<StorageRef>(id) else {
                        continue;
                    };
                    let Ok(canon) = sr.path.canonicalize() else {
                        continue;
                    };
                    self.index.entry(canon.clone()).or_default().push(id);
                    self.watch_parent(&canon);
                    self.dispatch_read(&canon);
                },
                AssetEvent::Destroyed => {
                    self.index.retain(|_path, ids| {
                        ids.retain(|&aid| aid != id);
                        !ids.is_empty()
                    });
                },
                _ => {},
            }
        }

        // --- Phase 2: Drain completed background reads ---
        while let Ok(result) = self.result_rx.try_recv() {
            self.in_flight.remove(&result.path);

            if self.dirty_while_in_flight.remove(&result.path) {
                self.dispatch_read(&result.path);
                continue;
            }

            let Some(ids) = self.index.get(&result.path) else {
                continue;
            };
            for &id in ids {
                let Some(sr) = assets.get::<StorageRef>(id) else {
                    continue;
                };
                if result.hash == sr.content_hash {
                    continue;
                }
                drop(sr);

                file_data.insert(id, Arc::clone(&result.bytes));
                assets.modify::<StorageRef>(id, |s| {
                    s.content_hash = result.hash;
                });
            }
        }

        // --- Phase 3: Drain OS notifications ---
        let notify_events: Vec<_> = self.notify_rx.try_iter().flatten().collect();
        for event in notify_events {
            if event.kind.is_modify() || event.kind.is_create() {
                for path in event.paths {
                    if let Ok(canon) = path.canonicalize() {
                        if self.index.contains_key(&canon) {
                            if self.in_flight.contains(&canon) {
                                self.dirty_while_in_flight.insert(canon);
                            } else {
                                self.dispatch_read(&canon);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Send a path to the background thread pool for reading and hashing.
    fn dispatch_read(
        &mut self,
        canon: &PathBuf,
    ) {
        if self.in_flight.insert(canon.clone()) {
            let _ = self.job_tx.send(canon.clone());
        }
    }

    fn watch_parent(
        &mut self,
        canon: &Path,
    ) {
        if let Some(dir) = canon.parent() {
            if self.watched_dirs.insert(dir.to_path_buf()) {
                let _ = self.watcher.watch(dir, notify::RecursiveMode::NonRecursive);
            }
        }
    }
}

// Drop: dropping `job_tx` causes background threads to exit when
// `recv()` returns `Err(RecvError)`.
