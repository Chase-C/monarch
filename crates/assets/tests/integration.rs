use std::error::Error;
use std::fmt;

use monarch_assets::*;

// --- Test types ---

#[derive(Debug, Clone, PartialEq)]
struct SourceData {
    value: i32,
}

#[derive(Debug, Clone, PartialEq)]
struct TargetData {
    doubled: i32,
}

// A simple bridge that doubles the source value.
struct DoubleBridge;

impl Bridge for DoubleBridge {
    type Source = SourceData;
    type Target = TargetData;
    type Context<'a> = ();

    fn sync(
        dirty: &[DirtyAsset<'_, SourceData, TargetData>],
        _ctx: &mut (),
    ) -> Vec<(AssetId, SyncResult<TargetData>)> {
        dirty
            .iter()
            .map(|asset| {
                (
                    asset.id,
                    SyncResult::Value(TargetData {
                        doubled: asset.source.value * 2,
                    }),
                )
            })
            .collect()
    }
}

// A bridge that always fails.
#[derive(Debug)]
struct TestError(String);
impl fmt::Display for TestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TestError: {}", self.0)
    }
}
impl Error for TestError {}

struct FailBridge;

impl Bridge for FailBridge {
    type Source = SourceData;
    type Target = TargetData;
    type Context<'a> = bool; // true = fail, false = succeed

    fn sync(
        dirty: &[DirtyAsset<'_, SourceData, TargetData>],
        should_fail: &mut bool,
    ) -> Vec<(AssetId, SyncResult<TargetData>)> {
        dirty
            .iter()
            .map(|asset| {
                if *should_fail {
                    (
                        asset.id,
                        SyncResult::Failed(Box::new(TestError("intentional".into()))),
                    )
                } else {
                    (
                        asset.id,
                        SyncResult::Value(TargetData {
                            doubled: asset.source.value * 2,
                        }),
                    )
                }
            })
            .collect()
    }
}

// A bridge that omits assets (async completion pattern).
struct AsyncBridge;
static ASYNC_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Bridge for AsyncBridge {
    type Source = SourceData;
    type Target = TargetData;
    type Context<'a> = ();

    fn sync(
        dirty: &[DirtyAsset<'_, SourceData, TargetData>],
        _ctx: &mut (),
    ) -> Vec<(AssetId, SyncResult<TargetData>)> {
        if !ASYNC_READY.load(std::sync::atomic::Ordering::Relaxed) {
            // Omit all assets — they'll be re-enqueued.
            return Vec::new();
        }
        dirty
            .iter()
            .map(|asset| {
                (
                    asset.id,
                    SyncResult::Value(TargetData {
                        doubled: asset.source.value * 3,
                    }),
                )
            })
            .collect()
    }
}

// Second bridge for multi-bridge tests.
#[derive(Debug, Clone, PartialEq)]
struct FinalData {
    tripled: i32,
}

struct TripleBridge;

impl Bridge for TripleBridge {
    type Source = SourceData;
    type Target = FinalData;
    type Context<'a> = ();

    fn sync(
        dirty: &[DirtyAsset<'_, SourceData, FinalData>],
        _ctx: &mut (),
    ) -> Vec<(AssetId, SyncResult<FinalData>)> {
        dirty
            .iter()
            .map(|asset| {
                (
                    asset.id,
                    SyncResult::Value(FinalData {
                        tripled: asset.source.value * 3,
                    }),
                )
            })
            .collect()
    }
}

// Teardowns for test types.
struct TargetTeardown;
impl Teardown for TargetTeardown {
    type Form = TargetData;
    type Context = Vec<(AssetId, TargetData)>;
    fn teardown(garbage: Vec<(AssetId, Self::Form)>, ctx: &mut Self::Context) {
        ctx.extend(garbage);
    }
}

struct FinalTeardown;
impl Teardown for FinalTeardown {
    type Form = FinalData;
    type Context = Vec<(AssetId, FinalData)>;
    fn teardown(garbage: Vec<(AssetId, Self::Form)>, ctx: &mut Self::Context) {
        ctx.extend(garbage);
    }
}

struct SourceTeardown;
impl Teardown for SourceTeardown {
    type Form = SourceData;
    type Context = ();
    fn teardown(_garbage: Vec<(AssetId, Self::Form)>, _ctx: &mut ()) {}
}

// --- Tests ---

#[test]
fn full_bridge_pipeline() {
    let mut assets = AssetManager::new();
    assets.register_bridge::<DoubleBridge>();

    let handle = assets
        .create()
        .with(SourceData { value: 21 })
        .bridge::<DoubleBridge>()
        .build();
    let id = handle.id();

    // Before running bridge, target doesn't exist.
    assert!(assets.get::<TargetData>(id).is_none());
    assert!(!assets.asset_ready(id));

    // Run bridge.
    assets.run_bridge::<DoubleBridge>(&mut ());

    // Target should exist with doubled value.
    let target = assets.get::<TargetData>(id).unwrap();
    assert_eq!(*target, TargetData { doubled: 42 });
    drop(target);

    assert!(assets.asset_ready(id));

    // Clean up.
    let mut target_garbage = Vec::new();
    drop(handle);
    assets.run_teardown::<TargetTeardown>(&mut target_garbage);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assets.reap_destroyed();
}

#[test]
fn async_completion_pattern() {
    ASYNC_READY.store(false, std::sync::atomic::Ordering::Relaxed);

    let mut assets = AssetManager::new();
    assets.register_bridge::<AsyncBridge>();

    let handle = assets
        .create()
        .with(SourceData { value: 10 })
        .bridge::<AsyncBridge>()
        .build();
    let id = handle.id();

    // First run — bridge omits, asset should be re-enqueued.
    assets.run_bridge::<AsyncBridge>(&mut ());
    assert!(assets.get::<TargetData>(id).is_none());
    assert!(!assets.asset_ready(id));

    // Signal completion.
    ASYNC_READY.store(true, std::sync::atomic::Ordering::Relaxed);

    // Second run — bridge processes.
    assets.run_bridge::<AsyncBridge>(&mut ());
    let target = assets.get::<TargetData>(id).unwrap();
    assert_eq!(*target, TargetData { doubled: 30 }); // value * 3
    drop(target);

    assert!(assets.asset_ready(id));

    // Clean up.
    let mut garbage = Vec::new();
    drop(handle);
    assets.run_teardown::<TargetTeardown>(&mut garbage);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assets.reap_destroyed();
}

#[test]
fn failed_asset_recovery() {
    let mut assets = AssetManager::new();
    assets.register_bridge::<FailBridge>();

    let handle = assets
        .create()
        .with(SourceData { value: 5 })
        .bridge::<FailBridge>()
        .build();
    let id = handle.id();

    // Run bridge with failure.
    let mut should_fail = true;
    assets.run_bridge::<FailBridge>(&mut should_fail);

    // Asset should be failed.
    assert!(!assets.asset_ready(id));
    let status = assets.bridge_status::<FailBridge>(id).unwrap();
    assert!(matches!(&*status, AssetStatus::Failed(_)));
    drop(status);

    // Modify source — should make asset dirty again.
    assets.modify::<SourceData>(id, |s| s.value = 10);

    // Run bridge without failure.
    should_fail = false;
    assets.run_bridge::<FailBridge>(&mut should_fail);

    // Asset should now be ready.
    assert!(assets.asset_ready(id));
    let target = assets.get::<TargetData>(id).unwrap();
    assert_eq!(*target, TargetData { doubled: 20 });
    drop(target);

    // Clean up.
    let mut garbage = Vec::new();
    drop(handle);
    assets.run_teardown::<TargetTeardown>(&mut garbage);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assets.reap_destroyed();
}

#[test]
fn asset_ready_with_multiple_bridges() {
    let mut assets = AssetManager::new();
    assets.register_bridge::<DoubleBridge>();
    assets.register_bridge::<TripleBridge>();

    let handle = assets
        .create()
        .with(SourceData { value: 7 })
        .bridge::<DoubleBridge>()
        .bridge::<TripleBridge>()
        .build();
    let id = handle.id();

    assert!(!assets.asset_ready(id));

    // Run only DoubleBridge.
    assets.run_bridge::<DoubleBridge>(&mut ());
    assert!(!assets.asset_ready(id)); // TripleBridge still Loading.

    // Run TripleBridge.
    assets.run_bridge::<TripleBridge>(&mut ());
    assert!(assets.asset_ready(id));

    let target = assets.get::<TargetData>(id).unwrap();
    assert_eq!(*target, TargetData { doubled: 14 });
    drop(target);

    let final_data = assets.get::<FinalData>(id).unwrap();
    assert_eq!(*final_data, FinalData { tripled: 21 });
    drop(final_data);

    // Clean up.
    let mut tg = Vec::new();
    let mut fg = Vec::new();
    drop(handle);
    assets.run_teardown::<TargetTeardown>(&mut tg);
    assets.run_teardown::<FinalTeardown>(&mut fg);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assets.reap_destroyed();
}

#[test]
fn destroy_pipeline() {
    let mut assets = AssetManager::new();
    assets.register_bridge::<DoubleBridge>();

    let handle = assets
        .create()
        .with(SourceData { value: 5 })
        .bridge::<DoubleBridge>()
        .build();
    let id = handle.id();

    // Run bridge so target exists.
    assets.run_bridge::<DoubleBridge>(&mut ());
    assert!(assets.get::<TargetData>(id).is_some());

    // Drop handle — asset should be queued for destruction.
    drop(handle);

    // Drain teardown first (should be empty since no garbage yet).
    let mut target_garbage = Vec::new();
    assets.run_teardown::<TargetTeardown>(&mut target_garbage);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assert!(target_garbage.is_empty());

    // Reap destroyed.
    assets.reap_destroyed();

    // Asset should be gone.
    assert!(assets.get::<SourceData>(id).is_none());
    assert!(assets.get::<TargetData>(id).is_none());

    // Garbage should now be in the queue (from remove_id during reap).
    assets.run_teardown::<TargetTeardown>(&mut target_garbage);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assert_eq!(target_garbage.len(), 1);
    assert_eq!(target_garbage[0].1, TargetData { doubled: 10 });
}

#[test]
fn shutdown_drains_all_garbage() {
    let mut assets = AssetManager::new();
    assets.register_bridge::<DoubleBridge>();

    let handle = assets
        .create()
        .with(SourceData { value: 42 })
        .bridge::<DoubleBridge>()
        .build();
    let id = handle.id();

    assets.run_bridge::<DoubleBridge>(&mut ());
    assert!(assets.get::<TargetData>(id).is_some());

    // Drop handle before shutdown (prevents DropGuard from sending
    // on a dropped channel).
    drop(handle);

    let mut target_garbage = Vec::new();
    assets.shutdown(|a| {
        a.run_teardown::<TargetTeardown>(&mut target_garbage);
        a.run_teardown::<SourceTeardown>(&mut ());
    });

    // Shutdown should have collected all garbage.
    assert!(!target_garbage.is_empty());
}

#[test]
fn debug_names() {
    let mut assets = AssetManager::new();
    assets.register_form::<SourceData>();

    let handle = assets
        .create()
        .named("my_asset")
        .with(SourceData { value: 1 })
        .build();
    let id = handle.id();

    assert_eq!(assets.debug_name(id), Some("my_asset".to_string()));

    let unnamed = assets.create().with(SourceData { value: 2 }).build();
    assert_eq!(assets.debug_name(unnamed.id()), None);

    drop(handle);
    drop(unnamed);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assets.reap_destroyed();
}

#[test]
fn event_emission_on_bridge_pipeline() {
    let mut assets = AssetManager::new();
    assets.register_bridge::<DoubleBridge>();

    let source_reader = assets.register_reader::<SourceData>();
    let target_reader = assets.register_reader::<TargetData>();

    let handle = assets
        .create()
        .with(SourceData { value: 5 })
        .bridge::<DoubleBridge>()
        .build();
    let id = handle.id();

    // Check source Created event.
    let source_events = assets.read_events::<SourceData>(source_reader);
    assert_eq!(source_events.len(), 1);
    assert_eq!(source_events[0], (id, AssetEvent::Created));

    // Run bridge.
    assets.run_bridge::<DoubleBridge>(&mut ());

    // Check target Created event.
    let target_events = assets.read_events::<TargetData>(target_reader);
    assert_eq!(target_events.len(), 1);
    assert_eq!(target_events[0], (id, AssetEvent::Created));

    // Modify source.
    assets.modify::<SourceData>(id, |s| s.value = 10);
    let source_events = assets.read_events::<SourceData>(source_reader);
    assert_eq!(source_events.len(), 1);
    assert_eq!(source_events[0], (id, AssetEvent::Updated));

    // Run bridge again — should recreate since target already exists.
    assets.run_bridge::<DoubleBridge>(&mut ());
    let target_events = assets.read_events::<TargetData>(target_reader);
    assert_eq!(target_events.len(), 1);
    assert_eq!(target_events[0], (id, AssetEvent::Recreated));

    // Clean up.
    let mut garbage = Vec::new();
    drop(handle);
    assets.run_teardown::<TargetTeardown>(&mut garbage);
    assets.run_teardown::<SourceTeardown>(&mut ());
    assets.reap_destroyed();
}
