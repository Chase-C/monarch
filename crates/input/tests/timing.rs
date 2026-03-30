use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    HeavyAttack,
    #[signal(bool)]
    LightAttack,
    #[signal(bool)]
    Sprint,
}

const GP: ContextId = ContextId::new("gp");

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn key_press(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: ms(ts),
    }
}

fn key_release(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: false,
        },
        timestamp: ms(ts),
    }
}

// ---------------------------------------------------------------------------
// Hold tests
// ---------------------------------------------------------------------------

#[test]
fn hold_started_on_press() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::HeavyAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).hold(ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press space
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100));

    // Signal should NOT be active yet (hold in progress)
    assert!(!input.storage().heavy_attack);

    // Should emit Started event
    assert_eq!(input.events().len(), 1);
    match &input.events()[0] {
        ActEvent::HeavyAttack { phase, value, .. } => {
            assert_eq!(*phase, Phase::Started);
            assert!(!value); // signal not active yet
        }
        _ => panic!("unexpected event"),
    }
}

#[test]
fn hold_completed_after_duration() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::HeavyAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).hold(ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press and hold
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100)); // Started

    // Advance past hold duration
    input.end_frame(ms(600));

    // Signal should now be active
    assert!(input.storage().heavy_attack);

    // Should emit Completed event
    let completed = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::HeavyAttack { phase: Phase::Completed, value: true, .. }));
    assert!(completed);
}

#[test]
fn hold_canceled_on_early_release() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::HeavyAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).hold(ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100));

    // Release before duration
    input.handle(key_release(KeyCode::Space, 300));
    input.end_frame(ms(300));

    assert!(!input.storage().heavy_attack);

    let canceled = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::HeavyAttack { phase: Phase::Canceled, .. }));
    assert!(canceled);
}

#[test]
fn hold_release_after_completion() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::HeavyAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).hold(ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press and hold past duration
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100));
    input.end_frame(ms(600)); // Completed
    assert!(input.storage().heavy_attack);

    // Release — should deactivate
    input.handle(key_release(KeyCode::Space, 700));
    input.end_frame(ms(700));
    assert!(!input.storage().heavy_attack);
}

// ---------------------------------------------------------------------------
// Tap tests
// ---------------------------------------------------------------------------

#[test]
fn tap_completed_on_quick_release() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::LightAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).tap(ms(200)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Quick press and release
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100)); // Started

    input.handle(key_release(KeyCode::Space, 150));
    input.end_frame(ms(150));

    // Signal should be active for this frame (pulse)
    assert!(input.storage().light_attack);

    let completed = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::LightAttack { phase: Phase::Completed, .. }));
    assert!(completed);

    // Next frame: pulse expires, signal resets
    input.end_frame(ms(166));
    assert!(!input.storage().light_attack);
}

#[test]
fn tap_canceled_on_slow_release() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::LightAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).tap(ms(200)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press and hold too long
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100));

    // Release after threshold
    input.handle(key_release(KeyCode::Space, 400));
    input.end_frame(ms(400));

    assert!(!input.storage().light_attack);

    let canceled = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::LightAttack { phase: Phase::Canceled, .. }));
    assert!(canceled);
}

// ---------------------------------------------------------------------------
// DoubleTap tests
// ---------------------------------------------------------------------------

#[test]
fn double_tap_completed_within_window() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Sprint).bind(
                Binding::new(Source::Key(KeyCode::KeyW)).double_tap(ms(300)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // First press
    input.handle(key_press(KeyCode::KeyW, 100));
    input.end_frame(ms(100));

    let started = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::Sprint { phase: Phase::Started, .. }));
    assert!(started);

    // Release
    input.handle(key_release(KeyCode::KeyW, 150));
    input.end_frame(ms(150));

    // Second press within window
    input.handle(key_press(KeyCode::KeyW, 200));
    input.end_frame(ms(200));

    assert!(input.storage().sprint);

    let completed = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::Sprint { phase: Phase::Completed, .. }));
    assert!(completed);
}

#[test]
fn double_tap_canceled_on_window_expiry() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Sprint).bind(
                Binding::new(Source::Key(KeyCode::KeyW)).double_tap(ms(300)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // First press
    input.handle(key_press(KeyCode::KeyW, 100));
    input.end_frame(ms(100));

    // Release
    input.handle(key_release(KeyCode::KeyW, 150));
    input.end_frame(ms(150));

    // Wait past window without second press
    input.end_frame(ms(500));

    assert!(!input.storage().sprint);

    let canceled = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::Sprint { phase: Phase::Canceled, .. }));
    assert!(canceled);
}

// ---------------------------------------------------------------------------
// Hold progress tests
// ---------------------------------------------------------------------------

#[test]
fn hold_progress_ramps_linearly() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::HeavyAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).hold(ms(1000)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press
    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100));

    // At 600ms: 500ms into hold of 1000ms = 0.5
    input.end_frame(ms(600));
    let progress = input.hold_progress_for(Act::HeavyAttack);
    assert!((progress - 0.5).abs() < 0.05);

    // After completion
    input.end_frame(ms(1100));
    let progress = input.hold_progress_for(Act::HeavyAttack);
    assert!((progress - 1.0).abs() < 0.01);
}

#[test]
fn hold_progress_zero_when_not_held() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::HeavyAttack).bind(
                Binding::new(Source::Key(KeyCode::Space)).hold(ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    assert_eq!(input.hold_progress_for(Act::HeavyAttack), 0.0);
}

#[test]
fn hold_progress_zero_for_non_hold_action() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::LightAttack)
                .bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    input.handle(key_press(KeyCode::Space, 100));
    input.end_frame(ms(100));

    assert_eq!(input.hold_progress_for(Act::LightAttack), 0.0);
}
