use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::id::AssetId;

/// A lightweight form that records where an asset lives on disk and a
/// content hash for change detection. Carries no file data — bytes
/// transit through `FileData` and are consumed by bridges.
pub struct StorageRef {
    pub path: PathBuf,
    /// blake3 content hash. `[0; 32]` sentinel means not yet hashed.
    pub content_hash: [u8; 32],
}

impl StorageRef {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            content_hash: [0; 32],
        }
    }
}

/// Side-channel between `FileWatcher` (producer) and load bridges
/// (consumer). Bytes are `Arc`-wrapped so multiple assets referencing
/// the same file share data without cloning.
pub struct FileData {
    pending: HashMap<AssetId, Arc<Vec<u8>>>,
}

impl Default for FileData {
    fn default() -> Self {
        Self::new()
    }
}

impl FileData {
    pub fn new() -> Self {
        Self {
            pending: HashMap::new(),
        }
    }

    /// Take the pending bytes for an asset, if available.
    pub fn take(
        &mut self,
        id: AssetId,
    ) -> Option<Arc<Vec<u8>>> {
        self.pending.remove(&id)
    }

    /// Stage bytes for an asset. Called by `FileWatcher`.
    pub(crate) fn insert(
        &mut self,
        id: AssetId,
        bytes: Arc<Vec<u8>>,
    ) {
        self.pending.insert(id, bytes);
    }
}
