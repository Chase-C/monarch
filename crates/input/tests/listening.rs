use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Jump,
}

const GP: ContextId = ContextId::new("gp");

fn key_press(code: KeyCode) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: Duration::from_millis(100),
    }
}

fn mouse_click() -> InputEvent {
    InputEvent {
        kind: InputEventKind::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        },
        timestamp: Duration::from_millis(100),
    }
}

fn gamepad_axis(axis: GamepadAxisKind, value: f32) -> InputEvent {
    InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad: 0,
            axis,
            value,
        },
        timestamp: Duration::from_millis(100),
    }
}

#[test]
fn captures_key() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.start_listening(ListenFilter::Any);
    input.handle(key_press(KeyCode::KeyA));
    input.end_frame(Duration::from_millis(100));

    let captured = input.poll_listen();
    assert_eq!(captured, Some(Source::Key(KeyCode::KeyA)));
}

#[test]
fn no_events_while_listening() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.start_listening(ListenFilter::Any);
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    // No action events should be emitted during listening
    assert!(input.events().is_empty());
    // Signal should not have changed
    assert!(!input.storage().jump);
}

#[test]
fn poll_clears_mode() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.start_listening(ListenFilter::Any);
    input.handle(key_press(KeyCode::KeyA));
    input.end_frame(Duration::from_millis(100));

    assert!(input.poll_listen().is_some());

    // Now normal evaluation should resume
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(200));

    assert!(input.storage().jump);
}

#[test]
fn stop_listening_clean() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.start_listening(ListenFilter::Any);
    input.stop_listening();

    assert_eq!(input.poll_listen(), None);

    // Normal evaluation resumes
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
}

#[test]
fn filter_keyboard_ignores_mouse() {
    let mut input = InputMap::<Act>::new(|_| {});

    input.start_listening(ListenFilter::Keyboard);
    input.handle(mouse_click());
    input.end_frame(Duration::from_millis(100));

    assert_eq!(input.poll_listen(), None);

    // But keyboard input should be captured
    input.start_listening(ListenFilter::Keyboard);
    input.handle(key_press(KeyCode::KeyX));
    input.end_frame(Duration::from_millis(200));

    assert_eq!(input.poll_listen(), Some(Source::Key(KeyCode::KeyX)));
}

#[test]
fn gamepad_axis_threshold() {
    let mut input = InputMap::<Act>::new(|_| {});

    // Small axis movement should not capture
    input.start_listening(ListenFilter::Gamepad);
    input.handle(gamepad_axis(GamepadAxisKind::LeftStickX, 0.3));
    input.end_frame(Duration::from_millis(100));

    assert_eq!(input.poll_listen(), None);

    // Large axis movement should capture
    input.start_listening(ListenFilter::Gamepad);
    input.handle(gamepad_axis(GamepadAxisKind::LeftStickX, 0.6));
    input.end_frame(Duration::from_millis(200));

    assert_eq!(
        input.poll_listen(),
        Some(Source::GamepadAxis(GamepadAxisKind::LeftStickX))
    );
}
