use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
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

#[test]
fn double_tap_uses_event_timestamp_not_frame_time() {
    // Double-tap with a 300ms window.
    // The press events have timestamps near the edge of the window,
    // but end_frame is called with a later `now`. If the implementation
    // incorrectly used `now` instead of the event timestamp for the
    // first press, the window could incorrectly expire.
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Sprint).bind(
                Binding::new(Source::Key(KeyCode::KeyW)).double_tap(ms(300)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // First press at t=100, but end_frame called at t=110 (slightly later)
    input.handle(key_press(KeyCode::KeyW, 100));
    input.end_frame(ms(110));

    // Release
    input.handle(key_release(KeyCode::KeyW, 150));
    input.end_frame(ms(160));

    // Second press at t=390 — 290ms after first press event (within 300ms window).
    // But 280ms after end_frame's `now` of 110 (also within window).
    // If the implementation used `now` (110) for first_press_ts, the delta
    // would be 390-110=280ms (still within window).
    // But the key test: if first_press_ts is the event timestamp (100),
    // delta is 390-100=290ms (still within window, so it should fire).
    input.handle(key_press(KeyCode::KeyW, 390));
    input.end_frame(ms(400));

    assert!(input.storage().sprint, "double-tap should fire: second press within 300ms of first press event");
}

#[test]
fn double_tap_edge_case_just_outside_window_with_event_timestamp() {
    // Test the edge case where using event timestamp vs frame time matters.
    // Double-tap window: 200ms
    // First press event: t=50, end_frame now=100
    // Second press event: t=260
    // If using event timestamp (50): delta = 260-50 = 210ms > 200ms → should NOT fire
    // If using frame time (100): delta = 260-100 = 160ms < 200ms → would incorrectly fire
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Sprint).bind(
                Binding::new(Source::Key(KeyCode::KeyW)).double_tap(ms(200)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // First press at t=50, end_frame at t=100 (50ms later)
    input.handle(key_press(KeyCode::KeyW, 50));
    input.end_frame(ms(100));

    // Release
    input.handle(key_release(KeyCode::KeyW, 120));
    input.end_frame(ms(130));

    // Second press at t=260 — 210ms after first press event (outside 200ms window)
    input.handle(key_press(KeyCode::KeyW, 260));
    input.end_frame(ms(270));

    // Should NOT fire — 260 - 50 = 210ms > 200ms window
    assert!(!input.storage().sprint,
        "double-tap should NOT fire: second press is 210ms after first press event (outside 200ms window)");

    // But a new Started should have been emitted (new sequence begins)
    let started = input
        .events()
        .iter()
        .any(|e| matches!(e, ActEvent::Sprint { phase: Phase::Started, .. }));
    assert!(started, "a new Started event should begin a fresh double-tap sequence");
}
