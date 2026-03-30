use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Jump,
    #[signal([f32; 2])]
    Look,
}

const GAMEPLAY: ContextId = ContextId::new("gameplay");
const MENU: ContextId = ContextId::new("menu");
const EPSILON: f32 = 1e-4;

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn key_press(code: KeyCode) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: Duration::from_millis(100),
    }
}

fn key_press_at(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: ms(ts),
    }
}

fn key_release_at(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: false,
        },
        timestamp: ms(ts),
    }
}

fn mouse_motion(dx: f64, dy: f64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::MouseMotion { dx, dy },
        timestamp: Duration::from_millis(100),
    }
}

#[test]
fn set_active_at_next_end_frame() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
        bind.context(MENU, |_ctx| {
            // Menu has no Jump binding
        });
    });

    // Activate GAMEPLAY, press Space
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));
    assert!(input.storage().jump);

    // Switch to MENU — Jump should become false since no binding in MENU
    input.set_active(&[MENU]);
    input.end_frame(Duration::from_millis(200));
    assert!(!input.storage().jump);
}

#[test]
fn zero_input_frame() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GAMEPLAY]);

    // end_frame with no handle() calls
    input.end_frame(Duration::from_millis(100));

    assert!(!input.storage().jump);
    assert!(input.events().is_empty());
}

#[test]
fn held_keys_persist_across_frames() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    // Press in frame 1
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));
    assert!(input.storage().jump);

    // Frame 2: no new events, key still held
    input.end_frame(Duration::from_millis(200));
    assert!(input.storage().jump);

    // Frame 3: still held
    input.end_frame(Duration::from_millis(300));
    assert!(input.storage().jump);
}

#[test]
fn mouse_delta_resets_per_frame() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Look)
                .bind(Binding::new(Source::MouseDelta));
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    // Frame 1: mouse motion
    input.handle(mouse_motion(10.0, 5.0));
    input.end_frame(Duration::from_millis(100));

    let look = input.storage().look;
    assert!((look[0] - 10.0).abs() < EPSILON);
    assert!((look[1] - 5.0).abs() < EPSILON);

    // Frame 2: no mouse events — delta should reset to [0,0]
    input.end_frame(Duration::from_millis(200));

    let look = input.storage().look;
    assert!((look[0]).abs() < EPSILON);
    assert!((look[1]).abs() < EPSILON);
}

#[test]
fn events_disabled_suppresses_emission() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Look)
                .events(false)
                .bind(Binding::new(Source::MouseDelta));
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    input.handle(mouse_motion(10.0, 5.0));
    input.end_frame(Duration::from_millis(100));

    // Signal should update
    let look = input.storage().look;
    assert!((look[0] - 10.0).abs() < EPSILON);

    // But no events should be emitted
    assert!(input.events().is_empty());
}

#[test]
fn events_disabled_is_per_context() {
    // GAMEPLAY has events disabled for Jump, MENU has events enabled for Jump.
    // When the winning binding comes from MENU, events should fire.
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump)
                .events(false)
                .bind(Source::Key(KeyCode::Space));
        });
        bind.context(MENU, |ctx| {
            ctx.action(Act::Jump)
                .bind(Source::Key(KeyCode::Enter));
        });
    });

    // Both contexts active; GAMEPLAY is higher priority (index 0)
    input.set_active(&[GAMEPLAY, MENU]);
    input.end_frame(Duration::ZERO);

    // Press Enter — binds to Jump via MENU (events enabled)
    input.handle(InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Enter,
            pressed: true,
        },
        timestamp: Duration::from_millis(100),
    });
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
    // Event should fire because the winning binding came from MENU where events are enabled
    assert!(!input.events().is_empty(), "events should fire from MENU context where they are enabled");
}

#[test]
fn events_disabled_suppresses_from_own_context() {
    // GAMEPLAY has events disabled for Jump. When the winning binding comes
    // from GAMEPLAY, events should be suppressed.
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump)
                .events(false)
                .bind(Source::Key(KeyCode::Space));
        });
        bind.context(MENU, |ctx| {
            ctx.action(Act::Jump)
                .bind(Source::Key(KeyCode::Enter));
        });
    });

    input.set_active(&[GAMEPLAY, MENU]);
    input.end_frame(Duration::ZERO);

    // Press Space — binds to Jump via GAMEPLAY (events disabled)
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
    // Event should NOT fire because the winning binding came from GAMEPLAY
    assert!(input.events().is_empty(), "events should be suppressed from GAMEPLAY context");
}

// ---------------------------------------------------------------------------
// Context-scoped state: chords don't carry over
// ---------------------------------------------------------------------------

#[test]
fn chord_does_not_carry_over_from_prior_context() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
        bind.context(MENU, |ctx| {
            // Shift+Space chord in MENU
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::Space))
                    .and(Source::Key(KeyCode::ShiftLeft)),
            );
        });
    });

    // Start in GAMEPLAY, hold Shift
    input.set_active(&[GAMEPLAY]);
    input.end_frame(ms(0));
    input.handle(key_press_at(KeyCode::ShiftLeft, 100));
    input.end_frame(ms(200));

    // Switch to MENU — Shift was held in GAMEPLAY, but chord state resets
    input.set_active(&[MENU]);
    input.end_frame(ms(300));

    // Press Space — chord should NOT fire (Shift press wasn't seen by MENU machine)
    input.handle(key_press_at(KeyCode::Space, 400));
    input.end_frame(ms(500));

    assert!(!input.storage().jump, "chord should not carry over from prior context");
}

// ---------------------------------------------------------------------------
// Context-scoped state: hold timer doesn't carry over
// ---------------------------------------------------------------------------

#[test]
fn hold_timer_does_not_carry_over() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::KeyX));
        });
        bind.context(MENU, |ctx| {
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::KeyX)).hold(ms(500)),
            );
        });
    });

    // Start in GAMEPLAY, hold X for 1 second
    input.set_active(&[GAMEPLAY]);
    input.end_frame(ms(0));
    input.handle(key_press_at(KeyCode::KeyX, 100));
    input.end_frame(ms(1100));

    // Switch to MENU — X is still physically held, but the hold timer
    // in MENU should start fresh, not carry over the 1s from GAMEPLAY.
    input.set_active(&[MENU]);
    input.end_frame(ms(1200));

    // The hold hasn't completed yet (machine was just reset)
    assert!(!input.storage().jump, "hold timer should not carry over");

    // After 500ms more the hold still shouldn't complete — the machine
    // needs to see a fresh press event. X is held but the machine was
    // reset to node 0 (WaitActivation), so it needs a press event.
    input.end_frame(ms(1700));
    assert!(!input.storage().jump, "hold should require fresh press after context switch");
}

// ---------------------------------------------------------------------------
// Timing state doesn't leak between contexts
// ---------------------------------------------------------------------------

#[test]
fn timing_state_does_not_leak_across_contexts() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::KeyX)).hold(ms(2000)),
            );
        });
        bind.context(MENU, |ctx| {
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::KeyX)).hold(ms(2000)),
            );
        });
    });

    // Start in GAMEPLAY, hold X for 1.5s (not enough for 2s hold)
    input.set_active(&[GAMEPLAY]);
    input.end_frame(ms(0));
    input.handle(key_press_at(KeyCode::KeyX, 100));
    input.end_frame(ms(1600));

    assert!(!input.storage().jump, "hold not yet completed in GAMEPLAY");

    // Switch to MENU — even though X was held for 1.5s total,
    // MENU's machine starts fresh. The 1.5s does NOT count.
    input.set_active(&[MENU]);
    input.end_frame(ms(1700));
    assert!(!input.storage().jump, "hold should not carry over to MENU");

    // Even at 2.1s total, MENU's hold hasn't completed (needs fresh press)
    input.end_frame(ms(2200));
    assert!(!input.storage().jump, "stale timing should not satisfy hold in new context");
}
