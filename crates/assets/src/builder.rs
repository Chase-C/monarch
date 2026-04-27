use crate::bridge::Bridge;
use crate::id::AssetHandle;
use crate::manager::AssetManager;
use crate::status::{AssetState, AssetStatus};

pub struct AssetBuilder<'a> {
    assets: &'a AssetManager,
    handle: AssetHandle,
}

impl<'a> AssetBuilder<'a> {
    pub(crate) fn new(
        assets: &'a AssetManager,
        handle: AssetHandle,
    ) -> Self {
        Self { assets, handle }
    }

    /// Attach a debug name to this asset.
    pub fn named(
        self,
        name: impl Into<String>,
    ) -> Self {
        self.assets.debug_names().write().insert(self.handle.id(), name.into());
        self
    }

    /// Attach a form value to this asset.
    pub fn with<T: Send + Sync + 'static>(
        self,
        data: T,
    ) -> Self {
        debug_assert!(
            self.assets.has_form::<T>(),
            "Form type {} not registered — call register_form first",
            std::any::type_name::<T>(),
        );

        let mut store = self.assets.write_form::<T>();
        store.create(self.handle.id(), data);
        self
    }

    /// Register this asset with a bridge.
    pub fn bridge<B: Bridge>(self) -> Self
    where
        B::Source: Send + Sync,
        B::Target: Send + Sync,
    {
        debug_assert!(
            self.assets.has_bridge::<B>(),
            "Bridge {} not registered — call register_bridge first",
            std::any::type_name::<B>(),
        );

        debug_assert!(
            self.assets
                .read_form::<B::Source>()
                .arena
                .contains_key(self.handle.id()),
            "Asset does not have source form {} — call .with() before .bridge() for bridge {}",
            std::any::type_name::<B::Source>(),
            std::any::type_name::<B>(),
        );

        let mut states = self.assets.write_bridge_states::<B>();
        states.states.insert(
            self.handle.id(),
            AssetState {
                status: AssetStatus::Loading,
                last_synced_generation: 0,
            },
        );
        self
    }

    /// Finalize the asset and return its handle.
    pub fn build(self) -> AssetHandle {
        self.handle
    }
}
