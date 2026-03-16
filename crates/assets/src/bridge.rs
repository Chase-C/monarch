use std::error::Error;

use crate::id::AssetId;

/// What the framework yields to a bridge: the asset's ID, a reference
/// to its source data, and optionally the existing target value.
pub struct DirtyAsset<'a, S, T> {
    pub id: AssetId,
    pub source: &'a S,
    pub target: Option<&'a T>,
}

/// What the bridge returns to describe what it produced.
pub enum SyncResult<T> {
    /// A new or replacement target value.
    Value(T),
    /// Target was updated in-place via an external API.
    Updated,
    /// Bridge encountered an error processing this asset.
    Failed(Box<dyn Error + Send + Sync>),
}

/// A bridge is a pure transform: given a slice of dirty assets
/// (source data + optional existing target), produce a list of results.
///
/// `Context<'a>` is a GAT so bridges can borrow external resources
/// (e.g. GPU handles) for the duration of `sync` without requiring
/// `'static` lifetime hacks at the call site.
pub trait Bridge: 'static {
    type Source: 'static;
    type Target: 'static;
    type Context<'a>;

    fn sync(
        dirty: &[DirtyAsset<'_, Self::Source, Self::Target>],
        context: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<Self::Target>)>;
}
