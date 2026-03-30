use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Action,
    #[signal(bool)]
    Other,
}

const CTX_A: ContextId = ContextId::new("a");
const CTX_B: ContextId = ContextId::new("b");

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
// Basic precondition
// ---------------------------------------------------------------------------

#[test]
fn precondition_held_before_trigger_fires() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(CTX_A, |ctx| {
            ctx.action(Act::Action).bind(
                Binding::new(Source::Key(KeyCode::KeyW))
                    .precondition(Source::Key(KeyCode::ControlLeft)),
            );
        });
    });
    input.set_active(&[CTX_A]);
    input.end_frame(ms(0));

    // Hold Ctrl, then press W
    input.handle(key_press(KeyCode::ControlLeft, 100));
    input.handle(key_press(KeyCode::KeyW, 150));
    input.end_frame(ms(200));

    assert!(input.storage().action);
}

// ---------------------------------------------------------------------------
// Order-dependent: trigger before precondition does not fire
// ---------------------------------------------------------------------------

#[test]
fn trigger_before_precondition_does_not_fire() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(CTX_A, |ctx| {
            ctx.action(Act::Action).bind(
                Binding::new(Source::Key(KeyCode::KeyW))
                    .precondition(Source::Key(KeyCode::ControlLeft)),
            );
        });
    });
    input.set_active(&[CTX_A]);
    input.end_frame(ms(0));

    // Press W first, then Ctrl — precondition not met when W was pressed
    input.handle(key_press(KeyCode::KeyW, 100));
    input.handle(key_press(KeyCode::ControlLeft, 150));
    input.end_frame(ms(200));

    // W's press event was already processed without precondition.
    // The binding should not be active.
    assert!(!input.storage().action);
}

// ---------------------------------------------------------------------------
// Context independence: precondition survives context switch
// ---------------------------------------------------------------------------

#[test]
fn precondition_survives_context_switch() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(CTX_A, |ctx| {
            ctx.action(Act::Other).bind(Source::Key(KeyCode::Space));
        });
        bind.context(CTX_B, |ctx| {
            ctx.action(Act::Action).bind(
                Binding::new(Source::Key(KeyCode::KeyW))
                    .precondition(Source::Key(KeyCode::ControlLeft)),
            );
        });
    });

    // Start in context A, hold Ctrl
    input.set_active(&[CTX_A]);
    input.end_frame(ms(0));
    input.handle(key_press(KeyCode::ControlLeft, 100));
    input.end_frame(ms(200));

    // Switch to context B — Ctrl is still held in InputState
    input.set_active(&[CTX_B]);
    input.end_frame(ms(300));

    // Press W — precondition (Ctrl held) should be satisfied
    input.handle(key_press(KeyCode::KeyW, 400));
    input.end_frame(ms(500));

    assert!(input.storage().action);
}

// ---------------------------------------------------------------------------
// Precondition lost mid-hold cancels the hold
// ---------------------------------------------------------------------------

#[test]
fn precondition_lost_during_hold_cancels() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(CTX_A, |ctx| {
            ctx.action(Act::Action).bind(
                Binding::new(Source::Key(KeyCode::KeyX))
                    .hold(ms(500))
                    .precondition(Source::Key(KeyCode::ControlLeft)),
            );
        });
    });
    input.set_active(&[CTX_A]);
    input.end_frame(ms(0));

    // Hold Ctrl, then press X — hold timer starts
    input.handle(key_press(KeyCode::ControlLeft, 100));
    input.handle(key_press(KeyCode::KeyX, 150));
    input.end_frame(ms(200));

    // Release Ctrl mid-hold (X still held)
    input.handle(key_release(KeyCode::ControlLeft, 300));
    input.end_frame(ms(400));

    // Even after enough time for the hold, signal should not be active
    input.end_frame(ms(700));
    assert!(!input.storage().action);
}

// ---------------------------------------------------------------------------
// Multiple preconditions: all must be satisfied
// ---------------------------------------------------------------------------

#[test]
fn multiple_preconditions_all_required() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(CTX_A, |ctx| {
            ctx.action(Act::Action).bind(
                Binding::new(Source::Key(KeyCode::KeyS))
                    .precondition(Source::Key(KeyCode::ControlLeft))
                    .precondition(Source::Key(KeyCode::ShiftLeft)),
            );
        });
    });
    input.set_active(&[CTX_A]);
    input.end_frame(ms(0));

    // Only Ctrl held — not enough
    input.handle(key_press(KeyCode::ControlLeft, 100));
    input.handle(key_press(KeyCode::KeyS, 150));
    input.end_frame(ms(200));
    assert!(!input.storage().action);

    // Release S, hold both Ctrl+Shift, press S again
    input.handle(key_release(KeyCode::KeyS, 250));
    input.handle(key_press(KeyCode::ShiftLeft, 300));
    input.handle(key_press(KeyCode::KeyS, 350));
    input.end_frame(ms(400));
    assert!(input.storage().action);
}

// ---------------------------------------------------------------------------
// Specificity: binding with precondition evaluates before bare binding
// ---------------------------------------------------------------------------

#[test]
fn precondition_adds_specificity() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(CTX_A, |ctx| {
            // Bare binding for Other (specificity 0)
            ctx.action(Act::Other).bind(
                Binding::new(Source::Key(KeyCode::KeyW)).consumes(),
            );
            // Preconditioned binding for Action (specificity 1)
            ctx.action(Act::Action).bind(
                Binding::new(Source::Key(KeyCode::KeyW))
                    .precondition(Source::Key(KeyCode::ControlLeft))
                    .consumes(),
            );
        });
    });
    input.set_active(&[CTX_A]);
    input.end_frame(ms(0));

    // Hold Ctrl, press W — preconditioned binding should win and consume
    input.handle(key_press(KeyCode::ControlLeft, 100));
    input.handle(key_press(KeyCode::KeyW, 150));
    input.end_frame(ms(200));

    assert!(input.storage().action);
    assert!(!input.storage().other); // consumed by higher-specificity binding
}
