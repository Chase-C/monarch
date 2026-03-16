# Monarch Asset System — Design Document

## Table of Contents

- [Overview](#overview)
- [Core Types](#core-types)
  - [AssetId / AssetHandle](#assetid--assethandle)
  - [Tracked\<T\>](#trackedt--change-detected-wrapper)
  - [AssetEvent](#assetevent--form-lifecycle-events)
  - [EventRingBuffer / ReaderId](#eventringbuffer--readerid--cursor-based-event-consumption)
  - [DirtyAsset / SyncResult](#dirtyasset--syncresult--bridge-io)
- [FormStore](#formstore)
- [AssetManager](#assetmanager)
  - [AssetBuilder](#assetbuilder)
- [Bridge Trait](#the-bridge-trait)
  - [run\_bridge](#run_bridge)
  - [Example: Image Decode Bridge](#example-image-decode-bridge)
  - [Example: GPU Upload Bridge](#example-gpu-upload-bridge)
- [Storage & File Watching](#storage--file-watching)
  - [StorageRef](#storageref)
  - [FileData](#filedata--byte-handoff-buffer)
  - [FileWatcher](#filewatcher--change-detection-with-content-hashing)
  - [Example: Save Bridge](#example-save-bridge-write-back)
- [The Teardown Trait](#the-teardown-trait)
  - [reap\_destroyed](#reap_destroyed)
  - [Cleanup Pipeline](#cleanup-pipeline)
  - [Shutdown](#shutdown)
- [Game Loop](#game-loop)
- [Crate Dependencies](#crate-dependencies)
- [Design Tradeoffs](#design-tradeoffs)
- [Concurrency](#concurrency)
- [Testing Strategy](#testing-strategy)
- [Implementation Plan](#implementation-plan)

## Overview

The asset system manages data that exists in multiple **forms** — typed
representations at different locations (persistent storage, CPU memory, GPU
memory). Built on typed arenas (`SlotMap` / `SecondaryMap`) with push-based
dirty queues, the system presents two API surfaces:

- **Game code** interacts through an opaque `AssetManager` API: create assets
  via a builder, read/modify data by handle, and check bridge status.
  The manager is `Send + Sync` and shareable via `Arc` across task threads.
  Assets are destroyed automatically when their last handle is dropped.
- **Bridge authors** implement a single `sync` function that receives
  pre-filtered dirty assets and returns `SyncResult`s. The framework
  handles generation checks, state updates, and event emission.

Each form is stored in a `SecondaryMap` keyed by a global `AssetId`.
Mutations push the asset's ID into per-bridge dirty queues, so bridge
functions only process assets with actual changes — O(K) work for K
dirty assets, not O(N) for N total assets.

Asset forms emit lightweight lifecycle events (`Created`, `Updated`,
`Recreated`, `Destroyed`, `Failed`) that carry no owned data — old values
displaced by recreation or destruction are collected in a per-store
garbage queue and cleaned up exclusively via the `Teardown` trait.
Bridges determine whether a resource can be updated in-place
(`Updated`) or requires full reallocation (`Recreated`).

Game code embraces **late binding** — storing the stable `AssetId`
in scene structures and resolving the underlying GPU resource
dynamically during the render loop. Because events are `Copy`, any
number of systems can clone the event history concurrently to react
to lifecycle changes (e.g., patching Vulkan descriptor sets on
`Created`/`Recreated`).

## Core Types

### `AssetId` / `AssetHandle`

Every asset is identified by a generational index from a master `SlotMap`.
`AssetHandle` is the owning reference — when its last clone is dropped,
the asset is queued for destruction. `AssetId` (via `.id()`) is a weak
reference: safe to hold but silently resolves to nothing after destruction.

```rust
new_key_type! { pub struct AssetId; }

#[derive(Clone)]
pub struct AssetHandle {
    id: AssetId,
    drop_guard: Arc<DropGuard>,
}

struct DropGuard {
    id: AssetId,
    /// Unbounded channel — `AssetHandle` may be dropped from any
    /// thread (background tasks, async systems, ECS). An unbounded
    /// sender guarantees `Drop` never blocks.
    destroy_tx: crossbeam::channel::Sender<AssetId>,
}

impl Drop for DropGuard {
    fn drop(&mut self) {
        let _ = self.destroy_tx.send(self.id);
    }
}

impl AssetHandle {
    pub fn id(&self) -> AssetId { self.id }
}
```

### `Tracked<T>` — Change-Detected Wrapper

Pairs data with a generation counter. `Deref` provides transparent
reads; no `DerefMut` — mutation requires `modify()` or `set()`,
which bumps the generation.

```rust
pub struct Tracked<T> {
    data: T,
    generation: u64,
}

impl<T> Tracked<T> {
    pub fn new(data: T) -> Self {
        Self { data, generation: 1 }
    }

    pub fn get(&self) -> &T { &self.data }

    pub fn modify(&mut self, f: impl FnOnce(&mut T)) {
        f(&mut self.data);
        self.generation += 1;
    }

    pub fn set(&mut self, data: T) {
        self.data = data;
        self.generation += 1;
    }

    pub fn touch(&mut self) { self.generation += 1; }

    pub fn into_inner(self) -> T { self.data }

    pub fn generation(&self) -> u64 { self.generation }
}

impl<T> Deref for Tracked<T> {
    type Target = T;
    fn deref(&self) -> &T { &self.data }
}
```

> **Note on generation overflow**: The `u64` generation counter starts at 1
> and increments by 1 on each mutation. At 1 billion mutations per second,
> overflow would take ~584 years. Wrapping is treated as unreachable and
> is not handled.

### `AssetEvent` — Form Lifecycle Events

Emitted by the framework whenever a form value is created, mutated,
replaced, or destroyed. `AssetEvent` is a lightweight, copyable flag
— it carries no owned data. Old values are routed to the garbage
queue instead (see [Teardown](#the-teardown-trait)), so any number of
systems can cheaply clone the event history without ownership conflicts.

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AssetEvent {
    /// Form value was inserted for the first time.
    Created,
    /// Form value was updated in-place (resource shape unchanged).
    Updated,
    /// Form value was replaced — the old value could not be updated
    /// in-place (e.g., texture dimensions changed). The displaced
    /// value is in the form store's garbage queue.
    Recreated,
    /// Form value was removed during asset destruction. The removed
    /// value is in the form store's garbage queue.
    Destroyed,
    /// A bridge targeting this form type failed for this asset.
    /// Emitted on the bridge's *target* form store so consumers
    /// monitoring that form type can react (e.g., substitute a
    /// fallback texture). The error details are available via
    /// `bridge_status`.
    Failed,
}
```

### `EventRingBuffer` / `ReaderId` — Cursor-Based Event Consumption

Events are stored in a ring buffer with per-reader cursors. Each
consumer registers a `ReaderId` and reads events at its own pace.
Events are retained until all registered readers have advanced past
them — no frame-coupled clearing required. This allows systems
running at different cadences (rendering at 144Hz, physics at 60Hz,
networking at 30Hz) to consume events without missing any.

```rust
new_key_type! { pub struct ReaderId; }

/// Hard limit on buffered events. If the buffer exceeds this, `gc`
/// forcibly advances stalled readers so the oldest events can be
/// dropped. A stalled reader missing events is preferable to OOM.
const MAX_EVENTS: usize = 10_000;

pub struct EventRingBuffer {
    events: VecDeque<(AssetId, AssetEvent)>,
    /// Cursors are `AtomicUsize` so that `read` only needs `&self`,
    /// allowing `read_events` to take a read lock on the form store
    /// instead of a write lock. This avoids contention with `get()`.
    ///
    /// SAFETY INVARIANT: `gc()` mutates the deque and adjusts cursors,
    /// so it must only be called under a write lock on the owning
    /// `FormStore`. `read()` under a read lock and `gc()` under a
    /// write lock are mutually exclusive via the `RwLock`, which is
    /// what makes the atomic cursor scheme sound.
    readers: SlotMap<ReaderId, AtomicUsize>,
}

impl EventRingBuffer {
    pub fn new() -> Self {
        Self {
            events: VecDeque::new(),
            readers: SlotMap::with_key(),
        }
    }

    pub fn emit(&mut self, id: AssetId, event: AssetEvent) {
        self.events.push_back((id, event));
    }

    /// Register a new reader. The reader starts at the current end
    /// of the buffer (it won't see events emitted before registration).
    pub fn register_reader(&mut self) -> ReaderId {
        self.readers.insert(AtomicUsize::new(self.events.len()))
    }

    pub fn unregister_reader(&mut self, reader: ReaderId) {
        self.readers.remove(reader);
        self.gc();
    }

    /// Return all events since this reader's last read, advancing
    /// the cursor atomically. Only requires `&self` — the cursor is
    /// an `AtomicUsize`, and the deque is not mutated. Collects into
    /// an owned `Vec` so the caller does not hold a borrow into the
    /// deque (preventing aliasing issues if GC runs later).
    pub fn read(&self, reader: ReaderId) -> Vec<(AssetId, AssetEvent)> {
        let cursor = &self.readers[reader];
        let start = cursor.swap(self.events.len(), Ordering::AcqRel);
        let (head, tail) = self.events.as_slices();
        if start < head.len() {
            head[start..].iter().chain(tail.iter()).copied().collect()
        } else {
            tail[start - head.len()..].iter().copied().collect()
        }
    }

    /// Drop events that all readers have already consumed. If the
    /// buffer exceeds `MAX_EVENTS`, forcibly advances stalled readers
    /// so events can be reclaimed — a sluggish reader missing events
    /// is better than unbounded memory growth.
    ///
    /// Must only be called under a write lock on the owning `FormStore`.
    /// `read()` takes `&self` and indexes into the deque using cursor
    /// values — if `gc` ran concurrently, the drain + cursor adjustment
    /// would invalidate those indices.
    fn gc(&mut self) {
        let mut min_cursor = self.readers.values()
            .map(|c| c.load(Ordering::Acquire))
            .min()
            .unwrap_or(self.events.len());

        // If the buffer is over capacity, force-advance stalled
        // readers so we can reclaim the oldest events.
        if self.events.len() > MAX_EVENTS {
            let force_advance = self.events.len() - MAX_EVENTS;
            if force_advance > min_cursor {
                for cursor in self.readers.values() {
                    cursor.fetch_max(force_advance, Ordering::AcqRel);
                }
                min_cursor = force_advance;
            }
        }

        if min_cursor > 0 {
            self.events.drain(..min_cursor);
            for cursor in self.readers.values() {
                cursor.fetch_sub(min_cursor, Ordering::AcqRel);
            }
            // Verify no cursor was corrupted by the adjustment.
            debug_assert!(
                self.readers.values().all(|c| c.load(Ordering::Acquire) <= self.events.len()),
                "EventRingBuffer cursor exceeds event count after gc"
            );
        }
    }
}
```

### `DirtyAsset` / `SyncResult` — Bridge I/O

`DirtyAsset` is what the framework yields to a bridge: the asset's ID,
a reference to its source data, and optionally the existing target
value. `SyncResult` is what the bridge returns to describe what it
produced.

```rust
pub struct DirtyAsset<'a, S, T> {
    pub id: AssetId,
    pub source: &'a S,
    pub target: Option<&'a T>,
}

pub enum SyncResult<T> {
    /// A new or replacement target value. The framework determines
    /// whether to emit `Created` or `Recreated` based on whether a
    /// previous target existed in the form store.
    Value(T),
    /// Target was updated in-place via an external API (e.g., GPU
    /// re-upload to an existing texture handle). The arena value is
    /// unchanged — use `Value` for value types that need mutation.
    Updated,
    /// Bridge encountered an error processing this asset.
    Failed(Box<dyn Error + Send + Sync>),
}
```

Assets that appear in the `DirtyAsset` slice but are absent from the
returned results are automatically re-enqueued into the dirty queue —
no dedicated `Pending` variant is needed. The bridge simply omits
assets it cannot process yet (async-pending or throttled), and they
will reappear in the next `run_bridge` call.

### `AssetStatus` / `AssetState` / `BridgeStateStore` — Framework-Internal

Per-bridge, per-asset state managed entirely by `run_bridge`. Bridge
authors never see these types.

```rust
pub enum AssetStatus {
    Loading,
    Ready,
    Failed(Box<dyn Error + Send + Sync>),
}

pub(crate) struct AssetState {
    status: AssetStatus,
    /// Starts at 0; `Tracked::generation` starts at 1. This ensures
    /// the first `run_bridge` always sees the asset as dirty.
    last_synced_generation: u64,
}

pub(crate) struct BridgeStateStore {
    states: SecondaryMap<AssetId, AssetState>,
}
```

### `FormStore<T>` — Typed Arena with Dirty Queues and Events

```rust
pub struct FormStore<T: 'static> {
    pub arena: SecondaryMap<AssetId, Tracked<T>>,
    pub dirty_queues: HashMap<TypeId, Mutex<Vec<AssetId>>>,
    pub events: EventRingBuffer,
    pub garbage: Vec<(AssetId, T)>,
}

impl<T: 'static> FormStore<T> {
    pub fn drain_dirty<B: Bridge>(&self) -> Vec<AssetId> {
        self.dirty_queues
            .get(&TypeId::of::<B>())
            .map(|q| q.lock().drain(..).collect())
            .unwrap_or_default()
    }

    /// Insert a new form value. Emits `Created`.
    pub fn create(&mut self, id: AssetId, value: T) {
        self.arena.insert(id, Tracked::new(value));
        self.events.emit(id, AssetEvent::Created);
        for queue in self.dirty_queues.values() {
            queue.lock().push(id);
        }
    }

    /// Signal that an existing form value was updated in-place.
    /// Bumps the generation counter, emits `Updated`, and enqueues
    /// into all dirty queues.
    pub fn mark_updated(&mut self, id: AssetId) {
        debug_assert!(self.arena.contains_key(id),
            "mark_updated called for asset not present in this form store");
        if let Some(tracked) = self.arena.get_mut(id) {
            tracked.touch();
            self.events.emit(id, AssetEvent::Updated);
            for queue in self.dirty_queues.values() {
                queue.lock().push(id);
            }
        }
    }

    /// Replace a form value. If the old value exists, its data is
    /// pushed to the garbage queue and a `Recreated` event is emitted.
    /// If no previous value existed, emits `Created` instead.
    pub fn recreate(&mut self, id: AssetId, value: T) {
        let old = self.arena.insert(id, Tracked::new(value));
        match old {
            Some(old) => {
                self.garbage.push((id, old.into_inner()));
                self.events.emit(id, AssetEvent::Recreated);
            }
            None => {
                self.events.emit(id, AssetEvent::Created);
            }
        }
        for queue in self.dirty_queues.values() {
            queue.lock().push(id);
        }
    }
}
```

### `FormStoreErased` — Type-Erased Access

Enables downcasting and type-erased cleanup during destruction:

```rust
trait FormStoreErased: Any + Send + Sync {
    fn remove_id(&mut self, id: AssetId);
    fn has_garbage(&self) -> bool;
    /// Run event GC through the type-erased interface. Called by
    /// `reap_destroyed` which iterates all stores without concrete types.
    fn gc_events(&mut self);
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Send + Sync + 'static> FormStoreErased for FormStore<T> {
    fn remove_id(&mut self, id: AssetId) {
        if let Some(tracked) = self.arena.remove(id) {
            self.garbage.push((id, tracked.into_inner()));
            self.events.emit(id, AssetEvent::Destroyed);
        }
    }
    fn has_garbage(&self) -> bool {
        !self.garbage.is_empty()
    }
    fn gc_events(&mut self) {
        self.events.gc();
    }
    fn as_any(&self) -> &dyn Any { self }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}
```

## `AssetManager` — Public API

```rust
pub struct AssetManager {
    ids: RwLock<SlotMap<AssetId, ()>>,
    forms: HashMap<TypeId, RwLock<Box<dyn FormStoreErased>>>,
    bridge_states: HashMap<TypeId, RwLock<BridgeStateStore>>,
    /// Optional debug names for assets. Only populated when a name
    /// is provided via `AssetBuilder::named`. Used in assert/log
    /// messages to give human-readable context for opaque `AssetId`s.
    debug_names: RwLock<SecondaryMap<AssetId, String>>,
    /// Unbounded channel — Drop must never block.
    destroy_tx: crossbeam::channel::Sender<AssetId>,
    destroy_rx: crossbeam::channel::Receiver<AssetId>,
    pending_destroy: Mutex<Vec<AssetId>>,
    reaping: AtomicBool,
}

impl AssetManager {
    pub fn new() -> Self { ... }

    /// Register a form type. Must be called before any asset uses this
    /// type via `.with::<T>()` or as a bridge source/target. Requires
    /// `&mut self` — call during initialization before sharing via `Arc`.
    pub fn register_form<T: Send + Sync + 'static>(&mut self) {
        self.forms
            .entry(TypeId::of::<T>())
            .or_insert_with(|| RwLock::new(Box::new(FormStore::<T> {
                arena: SecondaryMap::new(),
                dirty_queues: HashMap::new(),
                events: EventRingBuffer::new(),
                garbage: Vec::new(),
            })));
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
            .or_insert_with(|| RwLock::new(BridgeStateStore {
                states: SecondaryMap::new(),
            }));
        let mut source = self.write_form::<B::Source>();
        source.dirty_queues.entry(TypeId::of::<B>())
            .or_insert_with(|| Mutex::new(Vec::new()));
    }

    /// Create an asset. All form types and bridges used by the builder
    /// must be pre-registered via `register_form` / `register_bridge`.
    /// Takes `&self` so it can be called through `Arc<AssetManager>`.
    pub fn create(&self) -> AssetBuilder<'_> { ... }

    pub fn get<T: 'static>(
        &self, id: AssetId,
    ) -> Option<MappedRwLockReadGuard<'_, T>> { ... }

    pub fn modify<T: 'static>(
        &self, id: AssetId, f: impl FnOnce(&mut T),
    ) {
        let mut store = self.write_form::<T>();
        if let Some(tracked) = store.arena.get_mut(id) {
            tracked.modify(f);
            // Tracked::modify already bumps generation.
            store.events.emit(id, AssetEvent::Updated);
            for queue in store.dirty_queues.values() {
                queue.lock().push(id);
            }
        }
    }

    pub fn bridge_status<B: Bridge>(
        &self, id: AssetId,
    ) -> Option<MappedRwLockReadGuard<'_, AssetStatus>> { ... }

    /// Returns `true` if every bridge registered for this asset has
    /// status `Ready`. An asset with no bridges is considered ready
    /// if it exists in the master `SlotMap` (it is purely data-driven
    /// and requires no processing). Returns `false` if the asset does
    /// not exist, or any bridge is still `Loading` or `Failed`.
    pub fn asset_ready(&self, id: AssetId) -> bool {
        let mut has_any_bridge = false;
        let all_ready = self.bridge_states.values().all(|lock| {
            let states = lock.read();
            match states.states.get(id) {
                Some(state) => {
                    has_any_bridge = true;
                    matches!(state.status, AssetStatus::Ready)
                }
                None => true, // Asset not registered with this bridge.
            }
        });
        if has_any_bridge {
            all_ready
        } else {
            // No bridges — asset is ready if it exists at all.
            self.ids.read().contains_key(id)
        }
    }

    /// Look up the debug name for an asset, if one was provided via
    /// `AssetBuilder::named`. Returns `None` if no name was set.
    pub fn debug_name(&self, id: AssetId) -> Option<String> {
        self.debug_names.read().get(id).cloned()
    }

    /// Bump a form's generation, emit `Updated`, and push to all dirty
    /// queues. Forces downstream bridges to re-process regardless of
    /// whether the data actually changed (e.g., GPU device lost).
    /// The generation bump causes previously-failed assets to
    /// re-enter the dirty queue, giving them another attempt.
    pub fn touch<T: 'static>(&self, id: AssetId) {
        let mut store = self.write_form::<T>();
        store.mark_updated(id);
    }

    /// Register an event reader for a form type. Returns a `ReaderId`
    /// that tracks this reader's cursor position in the ring buffer.
    /// The reader starts at the current end — it won't see events
    /// emitted before registration.
    pub fn register_reader<T: 'static>(&self) -> ReaderId {
        let mut store = self.write_form::<T>();
        store.events.register_reader()
    }

    /// Read all events for a form type since this reader's last read.
    /// Advances the cursor atomically. Only requires a read lock on
    /// the form store — does not block concurrent `get()` calls.
    /// Returns an owned `Vec` so the caller does not hold a borrow
    /// into the ring buffer — this is load-bearing: it prevents
    /// aliasing issues if GC runs (e.g., in `reap_destroyed`) while
    /// the caller is processing events.
    pub fn read_events<T: 'static>(
        &self,
        reader: ReaderId,
    ) -> Vec<(AssetId, AssetEvent)> {
        let store = self.read_form::<T>();
        store.events.read(reader)
    }

    pub fn reap_destroyed(&self) { ... }
    pub fn run_teardown<T: Teardown>(&self, context: &mut T::Context) { ... }

    pub(crate) fn read_form<T: 'static>(
        &self,
    ) -> MappedRwLockReadGuard<'_, FormStore<T>> { ... }

    pub(crate) fn write_form<T: 'static>(
        &self,
    ) -> MappedRwLockWriteGuard<'_, FormStore<T>> { ... }

    pub(crate) fn read_form_pair<A: 'static, B: 'static>(
        &self,
    ) -> (
        MappedRwLockReadGuard<'_, FormStore<A>>,
        MappedRwLockReadGuard<'_, FormStore<B>>,
    ) {
        debug_assert_ne!(
            TypeId::of::<A>(), TypeId::of::<B>(),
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

    pub(crate) fn read_bridge_states<B: Bridge>(
        &self,
    ) -> MappedRwLockReadGuard<'_, BridgeStateStore> { ... }

    pub(crate) fn write_bridge_states<B: Bridge>(
        &self,
    ) -> MappedRwLockWriteGuard<'_, BridgeStateStore> { ... }

    /// Acquire an upgradable read lock on a form store. Compatible
    /// with other readers but exclusive with writers and other
    /// upgradable locks on the same store.
    pub(crate) fn upgradable_form<T: 'static>(
        &self,
    ) -> RwLockUpgradableReadGuard<'_, FormStore<T>> { ... }

    /// Acquire upgradable read lock on form A and regular read lock
    /// on form B, in ascending TypeId order. Used by `run_bridge` to
    /// hold upgradable on the target and read on the source.
    ///
    /// `parking_lot` allows at most one upgradable lock per `RwLock`.
    /// If two bridges overlap on a form store (one holds upgradable,
    /// the other requests upgradable on the same store), the second
    /// blocks until the first releases. This cleanly serializes
    /// overlapping bridges without deadlocking, since both acquire
    /// locks in the same `TypeId` order.
    pub(crate) fn upgradable_form_pair<A: 'static, B: 'static>(
        &self,
    ) -> (
        MappedRwLockReadGuard<'_, FormStore<A>>,
        RwLockUpgradableReadGuard<'_, FormStore<B>>,
    ) { ... }

    pub(crate) fn upgradable_bridge_states<B: Bridge>(
        &self,
    ) -> RwLockUpgradableReadGuard<'_, BridgeStateStore> { ... }
}
```

## Asset Creation

`StorageRef` and other types referenced here are defined in
[Storage](#storage--file-watching) below.

```rust
let tex = assets.create()
    .with(StorageRef::new("assets/textures/albedo.png"))
    .bridge::<ImageDecodeBridge>()
    .bridge::<GpuUploadBridge<A>>()  // A: Api — requires `gpu` feature
    .build();
```

### `AssetBuilder`

Because all form stores and bridge state stores are pre-registered via
`register_form` / `register_bridge` (which require `&mut self`), the
builder only needs `&AssetManager`. This lets `create()` take `&self`,
so assets can be created through `Arc<AssetManager>` at runtime.

The `AssetId` is minted immediately in `create()`, and `.with()` /
`.bridge()` apply their mutations inline — no heap-allocated closures,
no `Vec` of boxed `FnOnce`. If the builder is dropped without calling
`.build()`, the `DropGuard` inside the handle fires and
`reap_destroyed` cleans up any partially-constructed forms. This means
asset creation performs zero heap allocations beyond the `Arc` for the
`DropGuard`.

```rust
pub struct AssetBuilder<'a> {
    assets: &'a AssetManager,
    handle: AssetHandle,
}

impl AssetManager {
    pub fn create(&self) -> AssetBuilder<'_> {
        let id = self.ids.write().insert(());
        let handle = AssetHandle {
            id,
            drop_guard: Arc::new(DropGuard {
                id,
                destroy_tx: self.destroy_tx.clone(),
            }),
        };
        AssetBuilder {
            assets: self,
            handle,
        }
    }
}

impl<'a> AssetBuilder<'a> {
    /// Attach a debug name to this asset. The name is stored in a
    /// `SecondaryMap` and included in assert/log messages.
    pub fn named(self, name: impl Into<String>) -> Self {
        self.assets.debug_names.write()
            .insert(self.handle.id, name.into());
        self
    }

    pub fn with<T: 'static>(self, data: T) -> Self {
        debug_assert!(
            self.assets.forms.contains_key(&TypeId::of::<T>()),
            "Form type {} not registered — call register_form first",
            std::any::type_name::<T>(),
        );

        let mut store = self.assets.write_form::<T>();
        store.create(self.handle.id, data);
        self
    }

    pub fn bridge<B: Bridge>(self) -> Self {
        debug_assert!(
            self.assets.bridge_states.contains_key(&TypeId::of::<B>()),
            "Bridge {} not registered — call register_bridge first",
            std::any::type_name::<B>(),
        );
        debug_assert!(
            self.assets.read_form::<B::Source>().arena.contains_key(self.handle.id),
            "Asset does not have source form {} — call .with() before .bridge() \
             for bridge {}",
            std::any::type_name::<B::Source>(),
            std::any::type_name::<B>(),
        );

        let mut states = self.assets.write_bridge_states::<B>();
        states.states.insert(self.handle.id, AssetState {
            status: AssetStatus::Loading,
            last_synced_generation: 0,
        });
        self
    }

    pub fn build(self) -> AssetHandle {
        self.handle
    }
}
```

## Bridge Functions

### The `Bridge` Trait

A bridge is a pure transform: given a slice of dirty assets (source
data + optional existing target), produce a list of results.

**`sync` should be fast.** `run_bridge` holds only *read* locks on
the source and target form stores during `sync` (write locks are
limited to draining the dirty queue beforehand and applying results
afterward). This means `get()` calls on those stores are not blocked
during sync, and independent bridges on disjoint types can run
concurrently. However, CPU-heavy work (image decoding, mesh
processing) should still use the async completion pattern to stay
within frame budget: `sync` kicks off background work and omits
the asset from the result vec. `run_bridge` automatically
re-enqueues omitted assets into the dirty queue, so they reappear
on the next call and the bridge can check for completed results.
Alternatively, bridges may throttle work (e.g., decode at most N
textures per `sync` call).

```rust
pub trait Bridge: 'static {
    type Source: 'static;
    type Target: 'static;
    type Context<'a>;

    fn sync(
        dirty: &[DirtyAsset<'_, Self::Source, Self::Target>],
        context: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<Self::Target>)>;
}
```

`Context<'a>` is a generic associated type (GAT) so that bridges can borrow
external resources for the duration of `sync`. Bridges that don't borrow
simply use an owned type (e.g. `type Context<'a> = ()`); the unused `'a`
is harmless. Bridges that need references — such as a GPU upload bridge that
borrows a resource manager — declare the lifetime naturally
(e.g. `type Context<'a> = GpuUploadContext<'a, A>`) and the borrow checker
enforces that the context outlives `run_bridge` at compile time.

### `run_bridge`

Uses a four-phase locking strategy to minimize contention.
See [Concurrency](#concurrency) for the full lock ordering rationale,
including the global invariant (bridge state before form stores,
ascending `TypeId` order for multiple form store locks) and the role
of `parking_lot`'s upgradable read locks in closing the Phase 2→3
race window.

```rust
impl AssetManager {
    pub fn run_bridge<B: Bridge>(&self, context: &mut B::Context<'_>) {
        assert_ne!(
            TypeId::of::<B::Source>(),
            TypeId::of::<B::Target>(),
            "Bridge Source and Target cannot be the same type"
        );

        // Phase 1 — Drain the dirty queue. Only requires a read lock
        // on the source FormStore; the queue itself is Mutex-protected.
        let dirty_ids = {
            let source = self.read_form::<B::Source>();
            source.drain_dirty::<B>()
        };

        if dirty_ids.is_empty() {
            return;
        }

        // Phase 2 — Acquire upgradable read locks on bridge state and
        // target (the stores we will write in Phase 3), plus a regular
        // read lock on source. Upgradable locks are shared with other
        // readers but exclusive with writers, so get() calls on these
        // stores are not blocked during sync. Build the DirtyAsset
        // slice, filter by generation, and call B::sync.
        //
        // Source/target locks are acquired in ascending TypeId order
        // (via upgradable_form_pair) to prevent ABBA deadlocks.
        let (results, source_gens, states, target) = {
            let states = self.upgradable_bridge_states::<B>();
            let (source, target) =
                self.upgradable_form_pair::<B::Source, B::Target>();

            let mut source_gens = Vec::new();
            let dirty: Vec<DirtyAsset<'_, B::Source, B::Target>> = dirty_ids
                .into_iter()
                .filter_map(|id| {
                    let tracked = source.arena.get(id)?;
                    let state = states.states.get(id)?;

                    if state.last_synced_generation >= tracked.generation() {
                        return None;
                    }

                    source_gens.push((id, tracked.generation()));

                    Some(DirtyAsset {
                        id,
                        source: tracked.get(),
                        target: target.arena.get(id).map(|t| t.get()),
                    })
                })
                .collect();

            let results = B::sync(&dirty, context);

            // Drop the source read lock — only bridge state and target
            // are needed for Phase 3.
            drop(source);

            (results, source_gens, states, target)
        };

        // Phase 3 — Upgrade bridge state and target locks to write.
        // This is atomic — no other writer can interleave between
        // Phase 2 and Phase 3.
        let mut states = RwLockUpgradableReadGuard::upgrade(states);
        let mut target = RwLockUpgradableReadGuard::upgrade(target);

        let gen_map: HashMap<AssetId, u64> =
            source_gens.into_iter().collect();

        let mut processed_ids = HashSet::with_capacity(results.len());

        for (id, result) in results {
            debug_assert!(
                gen_map.contains_key(&id),
                "Bridge returned SyncResult for AssetId not in the dirty set"
            );
            let Some(&source_gen) = gen_map.get(&id) else { continue };

            match result {
                SyncResult::Value(value) => {
                    // Framework determines Created vs Recreated based
                    // on whether the target form store already has a
                    // value for this asset.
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
                        // last_synced_generation is NOT updated — if
                        // the source changes later (via modify/touch),
                        // the asset will pass the generation filter
                        // and be retried automatically.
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

        // Drop write locks before re-enqueueing to respect lock
        // ordering (source lock may need to precede target lock).
        drop(states);
        drop(target);

        // Re-enqueue assets that were omitted from results (throttled
        // or async-pending). Failed assets are NOT re-enqueued — they
        // stay in `AssetStatus::Failed` until the source form changes
        // (via `modify` or `touch`), which pushes them back into the
        // dirty queue with a new generation.
        {
            let source = self.read_form::<B::Source>();
            if let Some(queue) = source.dirty_queues.get(&TypeId::of::<B>()) {
                let mut q = queue.lock();
                for &id in gen_map.keys() {
                    if processed_ids.contains(&id) {
                        continue;
                    }
                    q.push(id);
                }
            }
        }
    }
}
```

### Example: Image Decode Bridge

Demonstrates the async completion pattern for CPU-heavy work. The
bridge takes pre-loaded bytes from `FileData` (populated by
`FileWatcher`) and offloads decoding to a background thread pool.
Assets whose decode is still in progress are omitted from the result
vec; `run_bridge` automatically re-enqueues them so they reappear
on the next call.

```rust
struct ImageDecodeBridge;

/// Tracks in-flight decode jobs keyed by `AssetId`.
struct DecodeQueue { /* thread pool + completion channel */ }

impl DecodeQueue {
    /// If a completed result exists for this asset, return it.
    /// If bytes are provided and no decode is in-flight, spawn a
    /// decode task. Returns `Pending` if work is still in progress.
    fn poll(
        &mut self,
        id: AssetId,
        bytes: Option<Arc<Vec<u8>>>,
        path: &Path,
    ) -> DecodeStatus { ... }
}

enum DecodeStatus {
    /// Decode task spawned or still in progress.
    Pending,
    /// Decode finished — result is ready.
    Ready(Result<RawImage, DecodeError>),
}

impl Bridge for ImageDecodeBridge {
    type Source = StorageRef;
    type Target = RawImage;
    type Context<'a> = (FileData, DecodeQueue);

    fn sync(
        dirty: &[DirtyAsset<'_, StorageRef, RawImage>],
        ctx: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<RawImage>)> {
        let (file_data, decode_queue) = ctx;
        let mut results = Vec::new();

        for asset in dirty {
            // Take bytes from FileData if available (populated by
            // FileWatcher). On re-enqueued polls where the decode is
            // already in-flight, bytes will be None.
            let bytes = file_data.take(asset.id);

            match decode_queue.poll(asset.id, bytes, &asset.source.path) {
                DecodeStatus::Pending => continue,
                DecodeStatus::Ready(Ok(decoded)) => {
                    results.push((asset.id, SyncResult::Value(decoded)));
                }
                DecodeStatus::Ready(Err(e)) => {
                    results.push((asset.id, SyncResult::Failed(e.into())));
                }
            }
        }
        results
    }
}
```

### Example: GPU Upload Bridge

> **Note:** This bridge requires the `gpu` feature (`monarch-assets = { features = ["gpu"] }`).

Demonstrates how a bridge chooses between `Value` (new or replacement
allocation) and `Updated` (in-place re-upload) based on resource
shape. Also demonstrates **throttling**: the bridge processes at most
`MAX_UPLOADS_PER_FRAME` assets per sync call, omitting the rest from
the result vec. Omitted assets remain dirty and are re-processed next frame.

```rust
struct GpuUploadBridge<A: Api>(PhantomData<A>);

const MAX_UPLOADS_PER_FRAME: usize = 32;

/// Context struct holding mutable GPU references for the upload bridge.
struct GpuUploadContext<'a, A: Api> {
    resource_manager: &'a mut A::ResourceManager,
    dispatcher: &'a A::Dispatcher,
}

impl<A: Api + 'static> Bridge for GpuUploadBridge<A> {
    type Source = RawImage;
    type Target = GpuTexture;  // handle + bindless_index
    type Context<'a> = GpuUploadContext<'a, A>;

    fn sync(
        dirty: &[DirtyAsset<'_, RawImage, GpuTexture>],
        ctx: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<GpuTexture>)> {
        let mut results = Vec::new();

        for asset in dirty.iter().take(MAX_UPLOADS_PER_FRAME) {
            let rgba = asset.source.to_rgba8();

            if let Some(existing) = asset.target {
                // Try in-place re-upload (same dimensions).
                match upload_to_existing::<A>(ctx, existing.handle, &rgba, ...) {
                    Ok(true) => { results.push((asset.id, SyncResult::Updated)); continue; }
                    Ok(false) => { /* dimensions changed — fall through */ }
                    Err(e) => { results.push((asset.id, SyncResult::Failed(e))); continue; }
                }
            }

            // First upload or dimension change — create new texture.
            match upload_new::<A>(ctx, &rgba, asset.source.width, asset.source.height) {
                Ok(gpu_tex) => results.push((asset.id, SyncResult::Value(gpu_tex))),
                Err(e) => results.push((asset.id, SyncResult::Failed(e))),
            }
        }
        // Assets beyond MAX_UPLOADS_PER_FRAME are omitted from
        // results. run_bridge automatically re-enqueues them into the
        // dirty queue, so they are picked up on the next frame.
        results
    }
}
```

## Storage & File Watching

Storage is not a special subsystem — `StorageRef` is a plain form
type like any other. The framework has no opinion about file I/O.
Reading and writing files are bridge-level concerns, symmetric with
GPU upload/download. All interaction with the filesystem flows through
the asset system via bridges.

### `StorageRef` — File Metadata Form

A lightweight form that records where an asset lives on disk and a
content hash for change detection. `StorageRef` carries no file data
— bytes transit through `FileData` (below) and are consumed by
bridges.

```rust
pub struct StorageRef {
    pub path: PathBuf,
    pub content_hash: [u8; 32], // blake3
}

impl StorageRef {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            content_hash: [0; 32], // sentinel — FileWatcher sets the real hash
        }
    }
}
```

### `FileData` — Byte Handoff Buffer

A side-channel between `FileWatcher` (producer) and load bridges
(consumer). When the `FileWatcher` detects a real content change, it
stashes the bytes it already read (for hashing) into `FileData`.
The bridge takes ownership via `take()`. Bytes are `Arc`-wrapped so
multiple assets referencing the same file share data without cloning.
In steady state (no pending changes), `FileData` is empty.

```rust
pub struct FileData {
    pending: HashMap<AssetId, Arc<Vec<u8>>>,
}

impl FileData {
    pub fn new() -> Self {
        Self { pending: HashMap::new() }
    }

    /// Take the pending bytes for an asset, if available.
    /// Returns `None` on subsequent calls or if no data was staged.
    pub fn take(&mut self, id: AssetId) -> Option<Arc<Vec<u8>>> {
        self.pending.remove(&id)
    }
}
```

### `FileWatcher` — Change Detection with Content Hashing

Wraps the `notify` crate for cross-platform OS file notifications
(`inotify` on Linux, `FSEvents` on macOS, `ReadDirectoryChanges` on
Windows). Maintains a `PathBuf → Vec<AssetId>` reverse index built
automatically from `StorageRef` lifecycle events — no per-asset
registration call required from the user.

**All file I/O is offloaded to a background thread pool.** The main
thread never calls `std::fs::read` — `poll` only drains notifications
and completed results. When a file change is detected (or a new asset
is created), the watcher sends the path to a background thread that
reads the file, hashes it with `blake3`, and sends back the result.
The next `poll` picks up the completion and, if the hash differs from
the `StorageRef`'s stored hash, stages the bytes in `FileData`.

On each `poll`, the watcher:

1. Reads `StorageRef` events via its own `ReaderId` to discover newly
   created or destroyed assets and updates its internal index. For
   `Created` events, dispatches the path to the background thread pool
   for reading and hashing.
2. Drains completed read+hash results from the background pool.
   If the path was marked dirty while the read was in-flight (an OS
   notification arrived during the read), re-dispatches a fresh read
   and skips the stale result. Otherwise, compares the hash against
   the `StorageRef`'s stored `content_hash`. If different, stages
   bytes in `FileData` and updates the hash via `assets.modify`.
3. Drains OS file notifications. For each changed path, dispatches
   a read+hash job to the background pool. If a read is already
   in-flight for that path, marks it as dirty-while-in-flight so
   Phase 2 will re-dispatch when the current read completes.

**Write-back dedup**: When a save bridge writes a file and produces a
`StorageRef` with the content hash of what it wrote, the next OS
notification for that path triggers a background read+hash. The hash
matches the `StorageRef`'s stored value, so no change is reported. No
suppression tokens, no TTLs — deterministic and race-free.

**Directory watching**: The watcher monitors parent directories rather
than individual files, following `notify` best practice. This handles
editors that perform atomic saves (write temp → rename) which would
break per-file watches.

```rust
/// Result of a background read + hash operation.
/// Bytes are wrapped in `Arc` so multiple assets referencing the same
/// path can share the data without cloning.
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
    notify_rx: crossbeam::channel::Receiver<notify::Result<notify::Event>>,
    /// Directories already being watched (to avoid duplicate registrations).
    watched_dirs: HashSet<PathBuf>,
    /// Sender for dispatching read+hash jobs to the background pool.
    job_tx: crossbeam::channel::Sender<PathBuf>,
    /// Receiver for completed read+hash results.
    result_rx: crossbeam::channel::Receiver<ReadHashResult>,
    /// Paths currently being read (dedup in-flight jobs).
    in_flight: HashSet<PathBuf>,
    /// Paths that received an OS notification while a read was
    /// already in-flight. Checked when the in-flight read completes
    /// to re-dispatch a fresh read, avoiding stale results from
    /// files modified during the read.
    dirty_while_in_flight: HashSet<PathBuf>,
}

impl FileWatcher {
    pub fn new(assets: &AssetManager) -> Self {
        // Register a ReaderId for StorageRef events.
        let storage_reader = assets.register_reader::<StorageRef>();
        // Spawn a small thread pool (2–4 threads) that:
        // 1. Receives PathBuf from job_tx
        // 2. Reads the file, hashes with blake3
        // 3. Sends ReadHashResult back via result_tx
        ...
    }

    /// Call once per frame. Discovers new assets from `StorageRef`
    /// events, polls OS notifications, drains completed background
    /// reads, and stages bytes in `file_data` for assets whose
    /// content actually changed. Fully non-blocking on the main
    /// thread — no file I/O occurs here.
    pub fn poll(
        &mut self,
        assets: &AssetManager,
        file_data: &mut FileData,
    ) {
        // --- Phase 1: Update index from StorageRef lifecycle events ---
        for &(id, event) in &assets.read_events::<StorageRef>(
            self.storage_reader,
        ) {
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

                    // Dispatch initial load to background pool.
                    self.dispatch_read(&canon);
                }
                AssetEvent::Destroyed => {
                    // Cannot read the StorageRef here — remove_id has
                    // already removed it from the arena before emitting
                    // the Destroyed event. Instead, scan our own index
                    // to find and remove the asset by ID.
                    self.index.retain(|_path, ids| {
                        ids.retain(|&aid| aid != id);
                        !ids.is_empty()
                    });
                }
                _ => {}
            }
        }

        // --- Phase 2: Drain completed background reads ---
        while let Ok(result) = self.result_rx.try_recv() {
            self.in_flight.remove(&result.path);

            // If an OS notification arrived for this path while the
            // read was in-flight, the result may be stale. Re-dispatch
            // a fresh read and skip this result. This avoids relying
            // on mtime (which has poor resolution on some filesystems).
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
                    continue; // Content unchanged — write-back dedup.
                }

                file_data.pending.insert(id, Arc::clone(&result.bytes));
                assets.modify::<StorageRef>(id, |s| {
                    s.content_hash = result.hash;
                });
            }
        }

        // --- Phase 3: Drain OS notifications ---
        for event in self.notify_rx.try_iter().flatten() {
            if event.kind.is_modify() || event.kind.is_create() {
                for path in event.paths {
                    if let Ok(canon) = path.canonicalize() {
                        if self.index.contains_key(&canon) {
                            if self.in_flight.contains(&canon) {
                                // A read is already in-flight for this
                                // path. Mark it dirty so Phase 2
                                // re-dispatches when the read completes.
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

    /// Send a path to the background thread pool for reading and
    /// hashing, if no job is already in-flight for this path.
    fn dispatch_read(&mut self, canon: &PathBuf) {
        if self.in_flight.insert(canon.clone()) {
            let _ = self.job_tx.send(canon.clone());
        }
    }

    fn watch_parent(&mut self, canon: &Path) {
        if let Some(dir) = canon.parent() {
            if self.watched_dirs.insert(dir.to_path_buf()) {
                let _ = self.watcher.watch(
                    dir,
                    notify::RecursiveMode::NonRecursive,
                );
            }
        }
    }
}

impl Drop for FileWatcher {
    fn drop(&mut self) {
        // Dropping `job_tx` causes background threads to exit when
        // `recv()` returns `Err(RecvError)`. The `storage_reader`
        // should be unregistered from the AssetManager to avoid
        // blocking event GC — the caller must ensure the
        // `AssetManager` is still accessible or accept that events
        // will be retained until the manager itself is dropped.
    }
}
```

### Example: Save Bridge (Write-Back)

Demonstrates the reverse direction: serializing an in-memory form and
writing it to disk. The bridge produces a `StorageRef` as its target,
recording the path and content hash of what was written. The
`FileWatcher` automatically deduplicates the subsequent OS
notification because the content hash matches.

```rust
struct PlayerSaveBridge;

impl Bridge for PlayerSaveBridge {
    type Source = PlayerData;
    type Target = StorageRef;
    type Context<'a> = SaveQueue;

    fn sync(
        dirty: &[DirtyAsset<'_, PlayerData, StorageRef>],
        ctx: &mut Self::Context<'_>,
    ) -> Vec<(AssetId, SyncResult<StorageRef>)> {
        let mut results = Vec::new();

        for asset in dirty {
            // Determine save path from existing StorageRef if
            // available, or derive from context.
            let path = asset.target
                .map(|sr| sr.path.clone())
                .unwrap_or_else(|| ctx.default_save_path(asset.id));

            match ctx.poll(asset.id, asset.source, &path) {
                SaveStatus::Pending => continue,
                SaveStatus::Done { content_hash } => {
                    results.push((asset.id, SyncResult::Value(StorageRef {
                        path,
                        content_hash,
                    })));
                }
                SaveStatus::Failed(e) => {
                    results.push((asset.id, SyncResult::Failed(e.into())));
                }
            }
        }
        results
    }
}
```

## Teardown & Destruction

Cleanup is split into two concerns: **garbage collection** (disposing
of old values displaced by `Recreated` or removed by `Destroyed`)
and **arena scrubbing** (removing dead assets from all stores).

Old values never live inside events — they are pushed to the
`FormStore`'s garbage queue. The `Teardown` trait is the sole
mechanism for draining that queue, giving each form type a single,
predictable place to release resources.

### The `Teardown` Trait

Each teardown declares the form type whose garbage it collects and a
`Context` for external dependencies. The framework drains the garbage
queue and transfers ownership to the teardown function:

```rust
pub trait Teardown: 'static {
    type Form: 'static;
    type Context;

    fn teardown(
        garbage: Vec<(AssetId, Self::Form)>,
        context: &mut Self::Context,
    );
}
```

### `run_teardown`

Drains the garbage queue from the `FormStore` for the teardown's form
type and passes ownership to the teardown function. This collects
garbage from both `Recreated` operations (old values displaced by
bridges) and `Destroyed` operations (values removed during
`reap_destroyed`):

```rust
impl AssetManager {
    pub fn run_teardown<T: Teardown>(&self, context: &mut T::Context) {
        let garbage: Vec<(AssetId, T::Form)> = {
            let mut form = self.write_form::<T::Form>();
            std::mem::take(&mut form.garbage)
        };

        if !garbage.is_empty() {
            T::teardown(garbage, context);
        }
    }
}
```

### `reap_destroyed`

Pumps the destroy channel, runs event GC, and scrubs dead assets from
all arenas. Removed values are pushed to the garbage queue (via
`remove_id`) for collection by the *next* frame's `run_teardown`.
No closure parameter — teardown is called separately.

```rust
pub fn reap_destroyed(&self) {
    assert!(
        !self.reaping.swap(true, Ordering::Acquire),
        "reap_destroyed called recursively"
    );
    // RAII guard ensures the flag is reset even if we unwind.
    let _guard = scopeguard::guard((), |_| {
        self.reaping.store(false, Ordering::Release);
    });

    // Debug check: if any form store has undrained garbage from the
    // previous frame, a Teardown is missing for that form type.
    #[cfg(debug_assertions)]
    for lock in self.forms.values() {
        let store = lock.read();
        debug_assert!(
            !store.has_garbage(),
            "Form store has undrained garbage — register a Teardown \
             for this form type, or call run_teardown before reap_destroyed"
        );
    }

    // GC event ring buffers — drop events that all readers have
    // already consumed. Uses the type-erased gc_events() method
    // since we don't have concrete form types here.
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

    // Scrub all form arenas and bridge state stores.
    // Iterate stores in the outer loop to minimize lock acquisitions
    // (F+B locks regardless of how many assets are destroyed).
    //
    // Lock ordering: bridge states before form stores, ascending
    // TypeId within each group — matching the global invariant.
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
```

### Cleanup Pipeline

All old values flow through a single path: **garbage queue →
`run_teardown`**. There is no dual-path cleanup.

- **Recreated values**: When a bridge returns `SyncResult::Value` and
  a previous target existed, `FormStore::recreate` pushes the displaced
  value to `garbage`. `run_teardown` drains it the same frame.
- **Destroyed values**: When an asset is reaped, `remove_id` pushes
  the removed value to `garbage`. `run_teardown` drains it the
  *next* frame (since `reap_destroyed` runs after `run_teardown`).

**GPU destruction timing**: The dispatcher uses a 2-frame ring buffer
with timeline semaphores. A resource destroyed after frame N may still
be referenced by in-flight command buffers from frames N-1 or N-2.
`ResourceManager::destroy_texture` (and similar methods) handle this
internally by deferring the actual Vulkan resource free until the
dispatcher's timeline semaphore confirms no in-flight frames reference
the handle. Teardown code can call `destroy_texture` directly — the
deferred cleanup is transparent to the caller.

**Critical invariant**: Every form type holding resources that need
cleanup (GPU handles, file handles, etc.) **must** have a `Teardown`
registered. If not, the garbage queue will grow unboundedly. The
`debug_assert` in `reap_destroyed` catches this during development.

### Shutdown

Because garbage collection is a two-frame pipeline (destroyed in
frame N, drained by `run_teardown` in frame N+1), shutting down
immediately after a scene teardown will leak resources. CPU memory
is reclaimed by the OS, but leaking GPU handles (Vulkan descriptor
pools, buffers, images) causes validation layer errors or driver
panics.

`shutdown` performs a synchronous sweep: it forces all live assets
through the destroy pipeline and runs all registered teardowns until
every garbage queue is empty. Call this before destroying the graphics
context.

```rust
impl AssetManager {
    /// Synchronous shutdown. Forces all remaining assets through the
    /// destroy pipeline and drains all garbage queues. Must be called
    /// with `&mut self` (after reclaiming from `Arc` via
    /// `Arc::try_unwrap` or after all other references are dropped).
    ///
    /// `teardown_fn` is called repeatedly with the type-erased form
    /// stores until all garbage is drained. The caller provides the
    /// concrete teardown dispatch:
    ///
    /// ```rust
    /// assets.shutdown(|assets| {
    ///     assets.run_teardown::<GpuTextureTeardown>(&mut rm);
    ///     assets.run_teardown::<GpuBufferTeardown>(&mut rm);
    ///     // ... all registered teardowns ...
    /// });
    /// ```
    pub fn shutdown(&mut self, mut teardown_fn: impl FnMut(&AssetManager)) {
        // Force-destroy all live assets.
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

        // Drain garbage — may require multiple passes if teardowns
        // produce secondary garbage.
        const MAX_SHUTDOWN_PASSES: usize = 10;
        for pass in 0..MAX_SHUTDOWN_PASSES {
            teardown_fn(self);

            let any_remaining = self.forms.values()
                .any(|lock| lock.read().has_garbage());
            if !any_remaining {
                return;
            }

            if pass == MAX_SHUTDOWN_PASSES - 1 {
                // Collect TypeIds of stores with undrained garbage
                // for a useful error message.
                panic!(
                    "AssetManager::shutdown failed to drain all garbage \
                     after {} passes — a Teardown is likely missing for \
                     one or more form types",
                    MAX_SHUTDOWN_PASSES,
                );
            }
        }
    }
}
```

### Example: GPU Texture Teardown

```rust
struct GpuTextureTeardown<A: Api>(PhantomData<A>);

impl<A: Api + 'static> Teardown for GpuTextureTeardown<A> {
    type Form = GpuTexture;
    type Context = A::ResourceManager;

    fn teardown(
        garbage: Vec<(AssetId, GpuTexture)>,
        rm: &mut A::ResourceManager,
    ) {
        for (_id, gpu_tex) in garbage {
            if let Err(e) = rm.destroy_texture(gpu_tex.handle) {
                log::error!("Failed to destroy GPU texture: {}", e);
            }
        }
    }
}
```

## Game Loop

```rust
let mut assets = AssetManager::new();

// Register all bridge types up front (requires &mut self).
// GpuUploadBridge<A> and GpuTextureTeardown<A> require the `gpu` feature.
assets.register_bridge::<ImageDecodeBridge>();
assets.register_bridge::<GpuUploadBridge<A>>();

let mut file_watcher = FileWatcher::new(&assets);
let mut decode_ctx = (FileData::new(), DecodeQueue::new());

// create() takes &self — works before and after Arc wrapping.
let albedo = assets.create()
    .named("albedo")
    .with(StorageRef::new("assets/textures/albedo.png"))
    .bridge::<ImageDecodeBridge>()
    .bridge::<GpuUploadBridge<A>>()
    .build();

// Scene stores the AssetHandle for ownership, AssetId for lookups.
let albedo_id = albedo.id();
scene.albedo = albedo;

// Register event readers before sharing.
let tex_events = assets.register_reader::<GpuTexture>();

// Share across task threads.
let assets = Arc::new(assets);

loop {
    // 1. Poll file watcher — discovers new assets from StorageRef
    //    events, drains background read+hash completions, detects
    //    file changes via OS notifications. Fully non-blocking:
    //    file I/O runs on a background thread pool. Stages bytes in
    //    file_data and calls assets.modify on real content changes.
    file_watcher.poll(&assets, &mut decode_ctx.0);

    // 2. Run bridges — independent bridges on disjoint form types
    //    can run concurrently on separate task threads.
    assets.run_bridge::<ImageDecodeBridge>(&mut decode_ctx);
    let mut gpu_ctx = GpuUploadContext::<A> {
        resource_manager: &mut rm,
        dispatcher: &dispatcher,
    };
    assets.run_bridge::<GpuUploadBridge<A>>(&mut gpu_ctx);

    // 3. Drain garbage — collects old values from Recreated (this
    //    frame) and Destroyed (previous frame's reap).
    assets.run_teardown::<GpuTextureTeardown<A>>(&mut rm);

    // 4. Read events — each reader has an independent cursor into
    //    the ring buffer, so systems at different tick rates never
    //    miss events. Events are GC'd once all readers have consumed
    //    them.
    for (id, event) in assets.read_events::<GpuTexture>(tex_events) {
        match event {
            AssetEvent::Created | AssetEvent::Recreated => {
                // Update descriptor sets with the new handle.
                if let Some(gpu_tex) = assets.get::<GpuTexture>(id) {
                    update_descriptor_set(id, *gpu_tex);
                }
            }
            AssetEvent::Failed => {
                // Substitute a fallback texture. The asset will
                // retry automatically if its source changes.
                // Error details available via
                // assets.bridge_status::<GpuUploadBridge<A>>(id).
                update_descriptor_set(id, fallback_texture);
            }
            _ => {}
        }
    }

    // 5. Late binding: resolve AssetId → GPU handle at draw time.
    if let Some(gpu_tex) = assets.get::<GpuTexture>(albedo_id) {
        draw_mesh(&scene.mesh, *gpu_tex);
    }

    // 6. Scrub destroyed assets — pushes removed values to garbage
    //    queues, clears events. Garbage is collected next frame in
    //    step 3.
    assets.reap_destroyed();
}

// Shutdown: reclaim the AssetManager from the Arc and run a
// synchronous sweep to drain all garbage queues. Must happen
// before destroying the graphics context.
drop(file_watcher); // Drop the FileWatcher's ReaderId first.
let mut assets = Arc::try_unwrap(assets)
    .expect("all other Arc references must be dropped before shutdown");
assets.shutdown(|assets| {
    assets.run_teardown::<GpuTextureTeardown<A>>(&mut rm);
    // ... all registered teardowns ...
});
```

Calling bridges in the wrong order is safe — if a source form doesn't
exist yet, the dirty queue is empty. The only consequence is one frame
of latency.

## Crate Dependencies

`monarch-assets` is a leaf crate owning the framework types
(`AssetManager`, `Bridge`, `Teardown`, `FormStore`, etc.), the storage
layer (`StorageRef`, `FileData`, `FileWatcher`), and CPU-only bridges
(`ImageDecodeBridge`). GPU bridges (`GpuUploadBridge`,
`GpuTextureTeardown`, `GpuBufferTeardown`) also live in
`monarch-assets` behind the `gpu` feature flag, which adds an optional
dependency on `monarch-gpu`:

```
monarch-gpu             (pure GPU abstraction, no asset dependency)

monarch-assets          (framework: AssetManager, Bridge, Teardown, FormStore;
                         storage: StorageRef, FileData, FileWatcher;
                         CPU bridges: ImageDecodeBridge;
                         GPU bridges [feature = "gpu"]: GpuUploadBridge,
                           GpuTextureTeardown, GpuBufferTeardown)
  ↑ (optional, via `gpu` feature)
monarch-gpu
```

When the `gpu` feature is enabled, `monarch-assets` depends on
`monarch-gpu` and exposes GPU bridge types. Without the feature,
`monarch-assets` has no GPU dependency and remains a pure asset
framework crate.

New external dependencies for `monarch-assets`:
- `notify` — cross-platform OS file watching
- `blake3` — fast content hashing for change dedup
- `crossbeam-channel` — already in the dependency tree (used by
  `AssetHandle`'s drop channel and `notify`'s event delivery)
- `scopeguard` — RAII cleanup guard (used in `reap_destroyed`)
- `image` — CPU-side image decoding (PNG, JPEG)
- `thiserror` — structured error types
- `log` — logging facade
- `monarch-gpu` — optional, behind `gpu` feature (GPU bridge types)

## Design Tradeoffs

**Push-based dirty queues over scanning.** Per-bridge dirty queues give
O(K) work for K dirty assets rather than scanning all N assets every frame.

**Dirty queue broadcasting.** Mutations push to *all* dirty queues on a
form type, not just queues for bridges the asset opted into. The
framework skips assets with no internal `AssetState` entry during
`run_bridge`. This avoids per-asset bridge membership tracking at the
cost of O(bridges) extra no-op queue entries per mutation.

**Thread-safe with per-store locking.** Each `FormStore` and
`BridgeStateStore` is individually `RwLock`-protected, giving
fine-grained concurrency. See [Concurrency](#concurrency) for details.

**Type-erased stores with RwLock.** `HashMap<TypeId, RwLock<Box<dyn FormStoreErased>>>`
enables runtime registration of custom form types and bridges. The
alternative — a fully generic `AssetManager<FormA, FormB, ...>` —
is impractical: the set of form types depends on which bridges are
registered, which varies per application. Type erasure is confined
to the store lookup layer; once a `FormStore<T>` is retrieved via
downcast, all access is fully typed. The outer `HashMap` is frozen
after registration (`register_form` / `register_bridge` require
`&mut self`) and only read at runtime to locate the per-store `RwLock`.

**User-controlled execution order.** Bridge and teardown functions are
called explicitly in the game loop. Order is visible in code.

**Framework-managed bridge state.** `AssetState` (generation tracking,
status) is entirely internal to `run_bridge`. Bridges are pure
transforms: `&[DirtyAsset] → Vec<SyncResult>`. This eliminates an
entire class of bugs (forgotten state updates, stale generation checks).

**Explicit lifecycles over stable handles.** Hardware resources often
cannot be updated in-place if dimensions or formats change. Instead of
forcing the backend to use expensive indirection to maintain "stable"
handles, the framework emits `Recreated` events when a bridge returns
`SyncResult::Value` for an asset that already had a target. Game code
prefers O(1) late-binding lookups via `AssetId` rather than caching
fragile hardware handles.

**Ring buffer events with atomic reader cursors.** Events use a ring
buffer with per-reader `AtomicUsize` cursors (similar to Bevy's
`Events<T>`). Each consumer registers a `ReaderId` and reads at its
own pace — systems running at different tick rates (rendering at
144Hz, physics at 60Hz) never miss events. Atomic cursors allow
`read_events` to operate under a read lock on the form store,
avoiding contention with concurrent `get()` calls. Events are
garbage-collected once all registered readers have advanced past
them. This avoids the brittleness of frame-coupled clearing, which
silently drops events for any system not running in lockstep with
the main loop.

**Storage as a regular form, not a framework subsystem.** `StorageRef`
is a plain form type — the framework has no special I/O layer. File
reading and writing are bridge-level concerns, symmetric with GPU
upload. This means the asset framework is I/O-agnostic: bridges can
source data from files, network, procedural generation, or anything
else without framework changes. The `FileWatcher` utility handles
change detection and byte handoff for the common file-backed case.

**Content hashing for write-back dedup.** `FileWatcher` hashes file
contents on every OS notification and compares against the
`StorageRef`'s stored hash. This prevents the feedback loop where a
save bridge writes a file, the watcher detects the change, and a
load bridge re-reads it. The cost is one file read + `blake3` hash
per OS notification, but notifications are rare (human edits,
infrequent saves) and `blake3` is extremely fast (multi-GB/s with
SIMD). The alternative — suppression tokens with TTLs — is brittle
and timing-dependent.

**Immediate failure, no automatic retry.** When a bridge returns
`SyncResult::Failed`, the framework immediately sets
`AssetStatus::Failed`, emits `AssetEvent::Failed` on the target form
store, and does not re-enqueue. Recovery is driven by the source: if
the source form changes (via `modify` or `touch`), the asset's
generation advances and it re-enters the dirty queue automatically.
This keeps the framework simple and leaves retry policy to the
application layer — a system listening for `Failed` events can
implement its own backoff, fallback loading, or user notification as
appropriate.

**`debug_assert` for internal invariants, not `assert`.** Several
internal invariants — such as bridge `sync` returning `AssetId`s
not in the dirty set, `read_form_pair` called with identical types,
undrained garbage in `reap_destroyed`, and `Updated` on a
non-existent target — are guarded by `debug_assert` rather than
`assert`. This is intentional: these checks exist to catch logic
bugs during development and testing (where `debug_assertions` are
enabled), but their cost is not justified in release builds where
the hot paths they guard (bridge execution, form store access,
per-frame reaping) must stay as lean as possible. The
`parking_lot/deadlock_detection` feature in test builds provides an
additional safety net for lock ordering violations. If any of these
invariants are violated in release, the failure mode is graceful
degradation (skipped results via `gen_map.get()` returning `None`,
silent no-ops) rather than undefined behavior.

**Multi-source bridges and cross-asset dependencies are out of scope.**
Composite assets like materials that reference multiple textures use
late binding: the material stores `AssetId`s for its textures, and
the rendering system resolves them to GPU handles at draw time via
`get()`. No bridge needs to read multiple source form types.

**Dirty queues allow duplicate entries.** Dirty queues use `Vec<AssetId>`
rather than `HashSet`, so an asset modified N times between bridge runs
appears N times. The generation filter in `run_bridge` makes duplicates
into cheap no-ops (compare two `u64`s and skip). This avoids the
per-mutation cost of hashing `AssetId` and checking set membership,
which matters more for the common case (few modifications between runs)
than the degenerate case (rapid-fire modifications). If profiling
reveals dirty queue growth as a problem, switching to `HashSet` is a
localized change.

**`reap_destroyed` locks all stores.** Rather than tracking which form
types each asset participates in, `reap_destroyed` acquires write locks
on every form store and bridge state store. The `SecondaryMap::remove`
call for a non-participating asset is a fast no-op. This is acceptable
because `reap_destroyed` runs once per frame in a dedicated phase of
the game loop, never concurrently with bridges.

**Per-frame Vec allocations in bridge execution.** `drain_dirty`,
`run_bridge`'s internal structures, and `Bridge::sync` all allocate
fresh `Vec`s per bridge invocation. For the expected bridge count
(2–4 bridges, each processing a small dirty set most frames), this is
negligible. Reusable scratch buffers can be added later if allocation
pressure becomes measurable.

**Debug names always included.** `debug_names` is an unconditional
`SecondaryMap<AssetId, String>` rather than gated behind
`#[cfg(debug_assertions)]`. The memory cost for a few hundred assets
is negligible, and having consistent code paths between debug and
release simplifies testing and avoids conditional compilation surface.

## Concurrency

`AssetManager` is `Send + Sync` and designed to be shared across
threads via `Arc<AssetManager>`. Registration (`register_form`,
`register_bridge`) requires `&mut self` and must happen during
initialization before sharing. All other operations — including
`create()` — take `&self` and use per-store `RwLock`s for interior
mutability.

### Frozen Type Maps

The outer `HashMap<TypeId, RwLock<...>>` maps (for both forms and
bridge states) are only mutated by `register_form` and
`register_bridge`, which require `&mut AssetManager`. Once
registration is complete and the `AssetManager` is shared, these maps
are effectively frozen — runtime operations (including `create()`)
only perform `HashMap::get` lookups to locate the appropriate `RwLock`.

### Per-Store Locking

Each `FormStore<T>` and `BridgeStateStore` is wrapped in its own
`RwLock`. This gives fine-grained concurrency:

- **Read locks** (`RwLockReadGuard`): `get()`, `bridge_status()`,
  `read_events()` (cursor advancement is atomic, no write lock needed).
  Multiple threads can read different (or the same) form stores
  concurrently.
- **Write locks** (`RwLockWriteGuard`): `modify()`, `touch()`,
  `run_bridge()` (apply phase only), `run_teardown()`.
  A write lock on `FormStore<RawImage>` does not block a concurrent
  read or write on `FormStore<Handle<Texture>>`.
- **Dirty queue locks** (`Mutex`): Each per-bridge dirty queue within
  a `FormStore` is wrapped in its own `Mutex`, independent of the
  store's `RwLock`. This allows `drain_dirty` to operate under a read
  lock on the form store, avoiding write-lock contention during bridge
  execution.

This means two bridges with disjoint form types can run concurrently
on different threads — e.g., `ImageDecodeBridge` (StorageRef →
RawImage) and a hypothetical `MeshProcessBridge` (RawMesh → GpuMesh)
can execute in parallel.

### Lock Ordering

`run_bridge` uses a four-phase locking strategy with upgradable
read locks to eliminate the Phase 2→3 race window:

1. **Read-lock source** — drain the dirty queue (Mutex-protected
   independently from the form store's RwLock), then drop the lock.
2. **Upgradable-read-lock bridge state and target; read-lock source**
   (source/target in ascending `TypeId` order) — build the
   `DirtyAsset` slice, filter by generation, and execute `B::sync`.
   Upgradable read locks are shared with other readers, so `get()`
   calls on these stores are not blocked during sync. Drop the source
   read lock after sync completes.
3. **Upgrade bridge state and target to write locks** — this is
   atomic (no window for another writer to interleave). Apply
   `SyncResult`s and update bridge state. Drop write locks.
4. **Re-enqueue** — read-lock source form store to re-enqueue assets
   that were omitted from results (async-pending or throttled). Failed
   assets are not re-enqueued. This is a separate lock acquisition
   after Phase 3's write locks are released.

Because `RwLockUpgradableReadGuard` is exclusive with other
upgradable and write locks (but shared with regular read locks),
no other `run_bridge` call or `modify` can sneak in between
Phase 2 and Phase 3.

**Global invariant — all code paths must respect this order:**

1. Bridge state stores are always acquired before form stores.
2. When multiple form store locks are needed, they are acquired in
   ascending `TypeId` order.

This prevents ABBA deadlocks — even if bridge X has `Source=S,
Target=T` and bridge Y has `Source=T, Target=S`, both will lock in
the same `TypeId` order. Any future API additions must preserve
these ordering rules.

### `parking_lot`

All locks use `parking_lot::{RwLock, Mutex}` rather than `std::sync`.
Benefits: no poisoning (panics don't leave locks permanently broken),
smaller size, faster uncontended path, and `MappedRwLockWriteGuard` /
`MappedRwLockReadGuard` for ergonomic downcasted access into
type-erased stores. Enable the `parking_lot/deadlock_detection`
feature in test builds to automatically catch lock-ordering violations
during multi-threaded integration tests.

## Testing Strategy

### Unit Tests

- **`Tracked<T>` generation semantics**: new value starts at generation 1;
  `modify`, `set`, `touch` each bump by 1; `Deref` does not bump.
- **`EventRingBuffer` semantics**: `emit` appends; `read` returns
  events since last read and advances cursor; `gc` drops events consumed
  by all readers; unregistered reader does not block GC.
- **`EventRingBuffer` overflow**: register two readers, emit
  `MAX_EVENTS + 100` events without reading from reader A. Call `gc`.
  Verify reader A's cursor is forcibly advanced and the buffer is
  capped at `MAX_EVENTS`. Verify reader B (which read regularly) sees
  no dropped events.
- **`FormStore` event emission**: `create` emits `Created`; `mark_updated`
  emits `Updated` and bumps generation; `recreate` emits `Recreated` when
  a previous value exists, `Created` otherwise; `remove_id` emits
  `Destroyed` and pushes old value to garbage.
- **`FormStore` garbage queue**: garbage is empty after `take`; undrained
  garbage triggers the `debug_assert` in `reap_destroyed`.
- **`AssetBuilder` validation**: panics on unregistered form types and
  unregistered bridges.
- **`SyncResult` application**: `Updated` with no existing target is a
  debug assertion failure. Bridge results for `AssetId`s not in the dirty
  set are caught by debug assertion.

### Integration Tests

- **Full bridge pipeline**: create asset with source form, `run_bridge`,
  verify target form exists, events emitted correctly, and `AssetStatus`
  is `Ready`.
- **Async completion pattern**: create asset, `run_bridge` (returns no
  result — asset is re-enqueued), simulate async completion in bridge
  context, `run_bridge` again, verify target is created.
- **Failed asset recovery**: create asset, bridge returns `Failed`.
  Verify `AssetEvent::Failed` is emitted on the target form store
  and the asset is not re-enqueued. Bump source generation (via
  `modify` or `touch`), verify asset re-enters the dirty queue and
  is processed again on the next `run_bridge`.
- **`asset_ready` aggregate check**: create asset with two bridges,
  complete one bridge, verify `asset_ready` returns `false`. Complete
  the second bridge, verify `asset_ready` returns `true`.
- **`asset_ready` bridge-less asset**: create asset with `.with()` only
  (no `.bridge()`), verify `asset_ready` returns `true` immediately.
  Verify `asset_ready` returns `false` for a non-existent `AssetId`.
- **Debug names**: create asset with `.named("test")`, verify
  `debug_name(id)` returns `Some("test")`. Destroy the asset, verify
  the name is cleaned up.
- **Destroy pipeline**: drop all `AssetHandle` clones, `reap_destroyed`,
  verify `Destroyed` events emitted, `run_teardown` drains garbage.
- **Shutdown**: create multiple assets with GPU handles, call `shutdown`,
  verify all garbage queues are empty and all teardowns were invoked.
- **Multi-rate event consumption**: register two readers, read events
  from one every frame and the other every 3 frames. Verify both
  readers see all events with no gaps.

### Concurrency Tests

Enable `parking_lot/deadlock_detection` in test builds.

- **Concurrent bridge execution**: two bridges with disjoint Source/Target
  types run on separate threads for 10,000 iterations. Verify: no
  deadlocks (completes within 5 seconds), no panics, all assets reach
  `Ready`.
- **Overlapping form types**: bridge X with `Source=S, Target=T` and
  bridge Y with `Source=T, Target=S` run concurrently. Verify lock
  ordering prevents deadlocks.
- **Concurrent `create`/`get`/`modify`**: multiple threads creating,
  reading, and modifying assets concurrently. Verify no panics or data
  races.
- **Bridge + mutation contention**: one thread runs `run_bridge`
  continuously while another thread calls `modify` on the same form
  type. Verify no deadlocks and all mutations are eventually synced
  (generation tracking converges).

### FileWatcher Tests

- **Index from events**: create asset with `StorageRef`, call `poll`,
  verify internal index maps canonical path to the asset's ID.
- **Content hash dedup**: write file, `poll` (stages bytes, updates
  hash). Write the same content again, `poll` — verify no change
  reported (hash matches).
- **Write-back dedup**: save bridge produces `StorageRef` with hash H.
  Trigger OS notification for same file. `poll` hashes file → H,
  compares to StorageRef → H, no change reported.
- **Initial load**: create asset with `StorageRef` (hash `[0; 32]`).
  `poll` reads file, hashes, stages bytes in `FileData`, reports
  change. Verify `FileData::take` returns the bytes.
- **Destroyed cleanup**: destroy asset, `poll`, verify path removed
  from index.
- **Dirty-while-in-flight**: dispatch a background read for a file,
  inject an OS notification for the same path before the read
  completes. Verify the completed read is discarded and a fresh read
  is dispatched. Verify the second read's result is applied correctly.

### Benchmarks

- **O(K) verification**: create N=100,000 assets, mark K=10 dirty, verify
  `run_bridge` wall-clock time is independent of N (within 2x of the
  K=10, N=10 baseline).

## Implementation Plan

1. **Gut the existing crate.** Remove `AssetLoader`, `load_file`,
   `gltf::GltfScene`, `texture::upload_textures_batched`, and all
   supporting modules (`gltf/*`, `image.rs`, `texture.rs`, `error.rs`).
   The existing code is unused — it was an initial implementation
   that predates the lifecycle management design.
2. **Core types**: `Tracked<T>`, `AssetEvent`, `EventRingBuffer`,
   `ReaderId`, `DirtyAsset`, `SyncResult`, `AssetId`, `AssetHandle`,
   `FormStore<T>`, `FormStoreErased`, `Bridge` trait, `Teardown` trait.
   Framework-internal: `AssetStatus`, `AssetState`, `BridgeStateStore`.
3. **`AssetManager`**: Master `SlotMap`, type-erased maps, destroy channel.
   Builder API (`.with()`, `.bridge::<B>()`, `.build()`).
4. **Public API**: `register_form()`, `register_bridge()`, `get()`,
   `modify()`, `touch()`, `register_reader()`, `read_events()`,
   `bridge_status()`, `asset_ready()`, `debug_name()`, `shutdown()`,
   `run_bridge()`, `run_teardown()`,
   `reap_destroyed()`. `AssetBuilder`: `.named()`, `.with()`,
   `.bridge()`, `.build()`.
5. **Storage & file watching**: `StorageRef`, `FileData`, `FileWatcher`
   (with `notify` + `blake3` content hashing).
6. **CPU bridges** (monarch-assets): `ImageDecodeBridge`
   (StorageRef → RawImage).
7. **GPU bridges and teardown** (monarch-assets, `gpu` feature):
   `GpuUploadBridge` (RawImage → GpuTexture), `GpuTextureTeardown`,
   `GpuBufferTeardown`.
8. **Sponza integration**: Replace `GltfScene::load()` with per-asset
   builder + bridge functions.
9. **Hot-reload**: Already supported by `FileWatcher` — detects file
   changes, hashes for dedup, stages bytes, updates `StorageRef`.
   Bridges re-process automatically via dirty queue propagation.
