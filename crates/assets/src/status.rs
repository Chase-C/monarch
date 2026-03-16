use std::error::Error;

use slotmap::SecondaryMap;

use crate::id::AssetId;

pub enum AssetStatus {
    Loading,
    Ready,
    Failed(Box<dyn Error + Send + Sync>),
}

pub(crate) struct AssetState {
    pub status: AssetStatus,
    /// Starts at 0; `Tracked::generation` starts at 1. This ensures
    /// the first `run_bridge` always sees the asset as dirty.
    pub last_synced_generation: u64,
}

pub(crate) struct BridgeStateStore {
    pub states: SecondaryMap<AssetId, AssetState>,
}
