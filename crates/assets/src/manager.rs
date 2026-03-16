use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use crossbeam_channel::{Receiver, Sender};
use parking_lot::{
    Mutex, MappedRwLockReadGuard, MappedRwLockWriteGuard, RwLock,
    RwLockReadGuard, RwLockUpgradableReadGuard, RwLockWriteGuard,
};
use slotmap::{SecondaryMap, SlotMap};

use crate::bridge::{Bridge, DirtyAsset, SyncResult};
use crate::builder::AssetBuilder;
use crate::event::{AssetEvent, ReaderId};
use crate::form_store::{FormStore, FormStoreErased};
use crate::id::{AssetHandle, AssetId};
use crate::status::{AssetState, AssetStatus, BridgeStateStore};
use crate::teardown::Teardown;

pub struct AssetManager {
    ids: RwLock<SlotMap<AssetId, ()>>,
    forms: HashMap<TypeId, RwLock<Box<dyn FormStoreErased>>>,
    bridge_states: HashMap<TypeId, RwLock<BridgeStateStore>>,
    debug_names: RwLock<SecondaryMap<AssetId, String>>,
    destroy_tx: Sender<AssetId>,
    destroy_rx: Receiver<AssetId>,
    pending_destroy: Mutex<Vec<AssetId>>,
    reaping: AtomicBool,
}

impl AssetManager {
    pub fn new() -> Self {
        let (destroy_tx, destroy_rx) = crossbeam_channel::unbounded();
        Self {
            ids: RwLock::new(SlotMap::with_key()),
            forms: HashMap::new(),
            bridge_states: HashMap::new(),
            debug_names: RwLock::new(SecondaryMap::new()),
            destroy_tx,
            destroy_rx,
            pending_destroy: Mutex::new(Vec::new()),
            reaping: AtomicBool::new(false),
        }
    }

    /// Register a form type. Must be called before any asset uses this
    /// type. Requires `&mut self` — call during initialization.
    pub fn register_form<T: Send + Sync + 'static>(&mut self) {
        self.forms
            .entry(TypeId::of::<T>())
            .or_insert_with(|| {
                RwLock::new(Box::new(FormStore::<T> {
                    arena: SecondaryMap::new(),
                    dirty_queues: HashMap::new(),
                    events: crate::event::EventRingBuffer::new(),
                    garbage: Vec::new(),
                }))
            });
    }

    /// Register a bridge type. Creates form stores for `B::Source` and
    /// `B::Target` if they don't exist, creates the bridge state store,
    /// and initializes the dirty queue. Requires `&mut self`.
    pub fn register_bridge<B: Bridge>(&mut self)
    where
        B::Source: Send + Sync,
        B::Target: Send + Sync,
    {
        self.register_form::<B::Source>();
        self.register_form::<B::Target>();
        self.bridge_states
            .entry(TypeId::of::<B>())
            .or_insert_with(|| {
                RwLock::new(BridgeStateStore {
                    states: SecondaryMap::new(),
                })
            });
        let mut source = self.write_form::<B::Source>();
        source
            .dirty_queues
            .entry(TypeId::of::<B>())
            .or_insert_with(|| Mutex::new(Vec::new()));
    }

    pub(crate) fn has_form<T: 'static>(&self) -> bool {
        self.forms.contains_key(&TypeId::of::<T>())
    }

    pub(crate) fn has_bridge<B: Bridge>(&self) -> bool {
        self.bridge_states.contains_key(&TypeId::of::<B>())
    }

    /// Create an asset. Returns an `AssetBuilder` for configuring forms
    /// and bridges. Takes `&self` so it works through `Arc<AssetManager>`.
    pub fn create(&self) -> AssetBuilder<'_> {
        let id = self.ids.write().insert(());
        let handle = AssetHandle::new(id, self.destroy_tx.clone());
        AssetBuilder::new(self, handle)
    }

    /// Register an asset with a bridge without checking that the source
    /// form exists. Use this for chained bridges where the source form
    /// is produced by an earlier bridge (e.g. `RawImage` produced by
    /// `ImageDecodeBridge` before `GpuUploadBridge` runs).
    pub fn enroll_bridge<B: Bridge>(&self, id: AssetId)
    where
        B::Source: Send + Sync,
        B::Target: Send + Sync,
    {
        debug_assert!(
            self.has_bridge::<B>(),
            "Bridge {} not registered — call register_bridge first",
            std::any::type_name::<B>(),
        );

        let mut states = self.write_bridge_states::<B>();
        states.states.insert(
            id,
            AssetState {
                status: AssetStatus::Loading,
                last_synced_generation: 0,
            },
        );
    }

    /// Read a form value by asset ID.
    pub fn get<T: Send + Sync + 'static>(
        &self,
        id: AssetId,
    ) -> Option<MappedRwLockReadGuard<'_, T>> {
        let guard = self.read_form::<T>();
        if !guard.arena.contains_key(id) {
            return None;
        }
        Some(MappedRwLockReadGuard::map(guard, |store| {
            store.arena[id].get()
        }))
    }

    /// Mutate a form value. Bumps generation, emits `Updated`, pushes
    /// to all dirty queues.
    pub fn modify<T: Send + Sync + 'static>(&self, id: AssetId, f: impl FnOnce(&mut T)) {
        let mut store = self.write_form::<T>();
        if let Some(tracked) = store.arena.get_mut(id) {
            tracked.modify(f);
            store.events.emit(id, AssetEvent::Updated);
            for queue in store.dirty_queues.values() {
                queue.lock().push(id);
            }
        }
    }

    /// Bump a form's generation, emit `Updated`, and push to all dirty
    /// queues. Forces downstream bridges to re-process.
    pub fn touch<T: Send + Sync + 'static>(&self, id: AssetId) {
        let mut store = self.write_form::<T>();
        store.mark_updated(id);
    }

    /// Register an event reader for a form type.
    pub fn register_reader<T: Send + Sync + 'static>(&self) -> ReaderId {
        let mut store = self.write_form::<T>();
        store.events.register_reader()
    }

    /// Read all events for a form type since this reader's last read.
    pub fn read_events<T: Send + Sync + 'static>(
        &self,
        reader: ReaderId,
    ) -> Vec<(AssetId, AssetEvent)> {
        let store = self.read_form::<T>();
        store.events.read(reader)
    }

    /// Query bridge status for a specific asset.
    pub fn bridge_status<B: Bridge>(
        &self,
        id: AssetId,
    ) -> Option<MappedRwLockReadGuard<'_, AssetStatus>> {
        let guard = self.read_bridge_states::<B>();
        if !guard.states.contains_key(id) {
            return None;
        }
        Some(MappedRwLockReadGuard::map(guard, |store| {
            &store.states[id].status
        }))
    }

    /// Returns `true` if every bridge registered for this asset has
    /// status `Ready`. An asset with no bridges is considered ready
    /// if it exists in the master `SlotMap`.
    pub fn asset_ready(&self, id: AssetId) -> bool {
        let mut has_any_bridge = false;
        let all_ready = self.bridge_states.values().all(|lock| {
            let states = lock.read();
            match states.states.get(id) {
                Some(state) => {
                    has_any_bridge = true;
                    matches!(state.status, AssetStatus::Ready)
                }
                None => true,
            }
        });
        if has_any_bridge {
            all_ready
        } else {
            self.ids.read().contains_key(id)
        }
    }

    /// Look up the debug name for an asset.
    pub fn debug_name(&self, id: AssetId) -> Option<String> {
        self.debug_names.read().get(id).cloned()
    }

    /// Run a bridge: drain dirty queue, filter by generation, call
    /// `B::sync`, apply results. Uses a four-phase locking strategy.
    pub fn run_bridge<B: Bridge>(&self, context: &mut B::Context<'_>)
    where
        B::Source: Send + Sync,
        B::Target: Send + Sync,
    {
        assert_ne!(
            TypeId::of::<B::Source>(),
            TypeId::of::<B::Target>(),
            "Bridge Source and Target cannot be the same type"
        );

        // Phase 1 — Drain the dirty queue.
        let dirty_ids = {
            let source = self.read_form::<B::Source>();
            source.drain_dirty::<B>()
        };

        if dirty_ids.is_empty() {
            return;
        }

        // Phase 2 — Upgradable read locks on bridge state and target,
        // read lock on source. Build DirtyAsset slice, filter by
        // generation, call B::sync.
        let (results, source_gens, states_guard, target_guard) = {
            let states_guard = self.upgradable_bridge_states::<B>();
            let (source_guard, target_guard) =
                self.upgradable_form_pair::<B::Source, B::Target>();

            let target_store = target_guard
                .as_any()
                .downcast_ref::<FormStore<B::Target>>()
                .expect("FormStore type mismatch");

            let mut source_gens = Vec::new();
            let dirty: Vec<DirtyAsset<'_, B::Source, B::Target>> = dirty_ids
                .into_iter()
                .filter_map(|id| {
                    let tracked = source_guard.arena.get(id)?;
                    let state = states_guard.states.get(id)?;

                    if state.last_synced_generation >= tracked.generation() {
                        return None;
                    }

                    source_gens.push((id, tracked.generation()));

                    Some(DirtyAsset {
                        id,
                        source: tracked.get(),
                        target: target_store.arena.get(id).map(|t| t.get()),
                    })
                })
                .collect();

            let results = B::sync(&dirty, context);

            drop(source_guard);

            (results, source_gens, states_guard, target_guard)
        };

        // Phase 3 — Upgrade to write locks.
        let mut states = RwLockUpgradableReadGuard::upgrade(states_guard);
        let mut target_guard = RwLockUpgradableReadGuard::upgrade(target_guard);
        let target = target_guard
            .as_any_mut()
            .downcast_mut::<FormStore<B::Target>>()
            .expect("FormStore type mismatch");

        let gen_map: HashMap<AssetId, u64> = source_gens.into_iter().collect();
        let mut processed_ids = HashSet::with_capacity(results.len());

        for (id, result) in results {
            debug_assert!(
                gen_map.contains_key(&id),
                "Bridge returned SyncResult for AssetId not in the dirty set"
            );
            let Some(&source_gen) = gen_map.get(&id) else {
                continue;
            };

            match result {
                SyncResult::Value(value) => {
                    if target.arena.contains_key(id) {
                        target.recreate(id, value);
                    } else {
                        target.create(id, value);
                    }
                }
                SyncResult::Updated => target.mark_updated(id),
                SyncResult::Failed(e) => {
                    if let Some(state) = states.states.get_mut(id) {
                        state.status = AssetStatus::Failed(e);
                        target.events.emit(id, AssetEvent::Failed);
                    }
                    processed_ids.insert(id);
                    continue;
                }
            }

            processed_ids.insert(id);
            if let Some(state) = states.states.get_mut(id) {
                state.status = AssetStatus::Ready;
                state.last_synced_generation = source_gen;
            }
        }

        drop(states);
        drop(target_guard);

        // Phase 4 — Re-enqueue omitted (not failed) assets.
        {
            let source = self.read_form::<B::Source>();
            if let Some(queue) = source.dirty_queues.get(&TypeId::of::<B>()) {
                let mut q = queue.lock();
                for &id in gen_map.keys() {
                    if !processed_ids.contains(&id) {
                        q.push(id);
                    }
                }
            }
        }
    }

    /// Drain garbage from a form store and pass it to the teardown.
    pub fn run_teardown<T: Teardown>(&self, context: &mut T::Context)
    where
        T::Form: Send + Sync,
    {
        let garbage: Vec<(AssetId, T::Form)> = {
            let mut form = self.write_form::<T::Form>();
            std::mem::take(&mut form.garbage)
        };

        if !garbage.is_empty() {
            T::teardown(garbage, context);
        }
    }

    /// Pump the destroy channel, GC event buffers, and scrub dead
    /// assets from all arenas.
    pub fn reap_destroyed(&self) {
        assert!(
            !self.reaping.swap(true, Ordering::Acquire),
            "reap_destroyed called recursively"
        );
        let _guard = scopeguard::guard((), |_| {
            self.reaping.store(false, Ordering::Release);
        });

        // Debug check: undrained garbage means a Teardown is missing.
        #[cfg(debug_assertions)]
        for lock in self.forms.values() {
            let store = lock.read();
            debug_assert!(
                !store.has_garbage(),
                "Form store has undrained garbage — register a Teardown \
                 for this form type, or call run_teardown before reap_destroyed"
            );
        }

        // GC event ring buffers.
        for lock in self.forms.values() {
            lock.write().gc_events();
        }

        let mut pending = self.pending_destroy.lock();
        while let Ok(id) = self.destroy_rx.try_recv() {
            pending.push(id);
        }

        if pending.is_empty() {
            return;
        }

        // Scrub all stores. Lock ordering: bridge states before form stores,
        // ascending TypeId within each group.
        let mut ids = self.ids.write();
        let mut names = self.debug_names.write();
        for id in pending.iter() {
            ids.remove(*id);
            names.remove(*id);
        }

        let mut bridge_keys: Vec<_> = self.bridge_states.keys().collect();
        bridge_keys.sort();
        for key in &bridge_keys {
            let lock = &self.bridge_states[key];
            let mut states = lock.write();
            for &id in pending.iter() {
                states.states.remove(id);
            }
        }

        let mut form_keys: Vec<_> = self.forms.keys().collect();
        form_keys.sort();
        for key in &form_keys {
            let lock = &self.forms[key];
            let mut store = lock.write();
            for &id in pending.iter() {
                store.remove_id(id);
            }
        }

        pending.clear();
    }

    /// Synchronous shutdown. Forces all remaining assets through the
    /// destroy pipeline and drains all garbage queues.
    pub fn shutdown(&mut self, mut teardown_fn: impl FnMut(&AssetManager)) {
        let all_ids: Vec<AssetId> = self.ids.read().keys().collect();
        for lock in self.forms.values() {
            let mut store = lock.write();
            for &id in &all_ids {
                store.remove_id(id);
            }
        }
        for lock in self.bridge_states.values() {
            let mut states = lock.write();
            for &id in &all_ids {
                states.states.remove(id);
            }
        }
        self.ids.write().clear();

        const MAX_SHUTDOWN_PASSES: usize = 10;
        for pass in 0..MAX_SHUTDOWN_PASSES {
            teardown_fn(self);

            let any_remaining = self.forms.values().any(|lock| lock.read().has_garbage());
            if !any_remaining {
                return;
            }

            if pass == MAX_SHUTDOWN_PASSES - 1 {
                panic!(
                    "AssetManager::shutdown failed to drain all garbage \
                     after {} passes — a Teardown is likely missing for \
                     one or more form types",
                    MAX_SHUTDOWN_PASSES,
                );
            }
        }
    }

    // --- Internal lock helpers ---

    pub(crate) fn read_form<T: Send + Sync + 'static>(
        &self,
    ) -> MappedRwLockReadGuard<'_, FormStore<T>> {
        let lock = self
            .forms
            .get(&TypeId::of::<T>())
            .unwrap_or_else(|| {
                panic!(
                    "Form type {} not registered",
                    std::any::type_name::<T>()
                )
            });
        RwLockReadGuard::map(lock.read(), |store| {
            store
                .as_any()
                .downcast_ref::<FormStore<T>>()
                .expect("FormStore type mismatch")
        })
    }

    pub(crate) fn write_form<T: Send + Sync + 'static>(
        &self,
    ) -> MappedRwLockWriteGuard<'_, FormStore<T>> {
        let lock = self
            .forms
            .get(&TypeId::of::<T>())
            .unwrap_or_else(|| {
                panic!(
                    "Form type {} not registered",
                    std::any::type_name::<T>()
                )
            });
        RwLockWriteGuard::map(lock.write(), |store| {
            store
                .as_any_mut()
                .downcast_mut::<FormStore<T>>()
                .expect("FormStore type mismatch")
        })
    }

    #[allow(dead_code)]
    pub(crate) fn read_form_pair<A: Send + Sync + 'static, B: Send + Sync + 'static>(
        &self,
    ) -> (
        MappedRwLockReadGuard<'_, FormStore<A>>,
        MappedRwLockReadGuard<'_, FormStore<B>>,
    ) {
        debug_assert_ne!(
            TypeId::of::<A>(),
            TypeId::of::<B>(),
            "read_form_pair called with identical types"
        );
        if TypeId::of::<A>() < TypeId::of::<B>() {
            (self.read_form::<A>(), self.read_form::<B>())
        } else {
            let b = self.read_form::<B>();
            let a = self.read_form::<A>();
            (a, b)
        }
    }

    pub(crate) fn upgradable_form<T: Send + Sync + 'static>(
        &self,
    ) -> RwLockUpgradableReadGuard<'_, Box<dyn FormStoreErased>> {
        let lock = self
            .forms
            .get(&TypeId::of::<T>())
            .unwrap_or_else(|| {
                panic!(
                    "Form type {} not registered",
                    std::any::type_name::<T>()
                )
            });
        lock.upgradable_read()
    }

    /// Acquire upgradable read lock on form B (target) and regular read
    /// lock on form A (source), in ascending TypeId order.
    pub(crate) fn upgradable_form_pair<A: Send + Sync + 'static, B: Send + Sync + 'static>(
        &self,
    ) -> (
        MappedRwLockReadGuard<'_, FormStore<A>>,
        RwLockUpgradableReadGuard<'_, Box<dyn FormStoreErased>>,
    ) {
        debug_assert_ne!(
            TypeId::of::<A>(),
            TypeId::of::<B>(),
            "upgradable_form_pair called with identical types"
        );
        if TypeId::of::<A>() < TypeId::of::<B>() {
            let a = self.read_form::<A>();
            let b = self.upgradable_form::<B>();
            (a, b)
        } else {
            let b = self.upgradable_form::<B>();
            let a = self.read_form::<A>();
            (a, b)
        }
    }

    pub(crate) fn read_bridge_states<B: Bridge>(
        &self,
    ) -> MappedRwLockReadGuard<'_, BridgeStateStore> {
        let lock = self
            .bridge_states
            .get(&TypeId::of::<B>())
            .unwrap_or_else(|| {
                panic!(
                    "Bridge {} not registered",
                    std::any::type_name::<B>()
                )
            });
        RwLockReadGuard::map(lock.read(), |s| s)
    }

    pub(crate) fn write_bridge_states<B: Bridge>(
        &self,
    ) -> MappedRwLockWriteGuard<'_, BridgeStateStore> {
        let lock = self
            .bridge_states
            .get(&TypeId::of::<B>())
            .unwrap_or_else(|| {
                panic!(
                    "Bridge {} not registered",
                    std::any::type_name::<B>()
                )
            });
        RwLockWriteGuard::map(lock.write(), |s| s)
    }

    pub(crate) fn upgradable_bridge_states<B: Bridge>(
        &self,
    ) -> RwLockUpgradableReadGuard<'_, BridgeStateStore> {
        let lock = self
            .bridge_states
            .get(&TypeId::of::<B>())
            .unwrap_or_else(|| {
                panic!(
                    "Bridge {} not registered",
                    std::any::type_name::<B>()
                )
            });
        lock.upgradable_read()
    }

    #[allow(dead_code)]
    pub(crate) fn destroy_tx(&self) -> &Sender<AssetId> {
        &self.destroy_tx
    }

    pub(crate) fn debug_names(&self) -> &RwLock<SecondaryMap<AssetId, String>> {
        &self.debug_names
    }
}
