use std::sync::Arc;

use crossbeam_channel::Sender;
use slotmap::new_key_type;

new_key_type! { pub struct AssetId; }

#[derive(Clone)]
pub struct AssetHandle {
    id: AssetId,
    /// Ref-counted drop guard — when the last clone is dropped, the
    /// asset ID is sent to the destroy channel for cleanup.
    _drop_guard: Arc<DropGuard>,
}

struct DropGuard {
    id: AssetId,
    /// Unbounded channel — `AssetHandle` may be dropped from any
    /// thread (background tasks, async systems, ECS). An unbounded
    /// sender guarantees `Drop` never blocks.
    destroy_tx: Sender<AssetId>,
}

impl Drop for DropGuard {
    fn drop(&mut self) {
        let _ = self.destroy_tx.send(self.id);
    }
}

impl AssetHandle {
    pub fn id(&self) -> AssetId {
        self.id
    }

    pub(crate) fn new(
        id: AssetId,
        destroy_tx: Sender<AssetId>,
    ) -> Self {
        Self {
            id,
            _drop_guard: Arc::new(DropGuard { id, destroy_tx }),
        }
    }
}
