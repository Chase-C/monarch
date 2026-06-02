use std::time::Duration;

use monarch_input::{
    Gamepad, GamepadButton, GamepadId, InputActions, InputEvent, InputEventKind, InputMap, InputState, Key, KeyCode,
    Phase,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Jump,
    #[discrete]
    Fire,
}

#[test]
fn discrete_press_accessors_and_events_follow_ticks() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().bind(Key(KeyCode::Space));
    });

    let press = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Space,
            pressed: true,
        },
        timestamp: Duration::from_millis(7),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(8), Duration::from_millis(1));

    assert!(map.jump());
    assert!(map.jump_pressed());
    assert!(!map.jump_released());
    assert_eq!(map.events().count(), 1);
    assert_eq!(map.events().count(), 1);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Jump { phase: Phase::Activated, timestamp }) if *timestamp == Duration::from_millis(7))
    );

    map.tick(Duration::from_millis(9), Duration::from_millis(1));
    assert!(map.jump());
    assert!(!map.jump_pressed());
    assert!(map.events().next().is_none());

    let release = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Space,
            pressed: false,
        },
        timestamp: Duration::from_millis(12),
    };
    raw.handle(&release);
    map.handle(&release, &raw);
    map.tick(Duration::from_millis(13), Duration::from_millis(1));

    assert!(!map.jump());
    assert!(!map.jump_pressed());
    assert!(map.jump_released());
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Jump { phase: Phase::Deactivated, timestamp }) if *timestamp == Duration::from_millis(12))
    );
}

#[test]
fn events_false_suppresses_public_events_but_not_values_or_edges() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().events(false).bind(Key(KeyCode::Space));
    });
    let press = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Space,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert!(map.jump());
    assert!(map.jump_pressed());
    assert!(map.events().next().is_none());
}

#[test]
fn reset_then_sync_deactivates_held_action_on_next_tick() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().bind(Key(KeyCode::Space));
    });

    let press = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Space,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(map.jump());

    raw.reset();
    map.sync(&raw);
    map.tick(Duration::from_millis(3), Duration::from_millis(1));

    assert!(!map.jump());
    assert!(map.jump_released());
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Jump { phase: Phase::Deactivated, timestamp }) if *timestamp == Duration::from_millis(3))
    );
}

#[test]
fn clear_pending_drops_edges_without_clearing_held_state_or_public_events() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().bind(Key(KeyCode::Space));
        m.fire().bind(Key(KeyCode::A));
    });

    let press_jump = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Space,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press_jump);
    map.handle(&press_jump, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.events().count(), 1);
    assert!(map.jump());

    let press_fire = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::A,
            pressed: true,
        },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&press_fire);
    map.handle(&press_fire, &raw);
    map.clear_pending();
    assert_eq!(map.events().count(), 1);
    map.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert!(map.jump());
    assert!(map.fire());
    assert!(!map.fire_pressed());
    assert!(map.events().next().is_none());
}

#[test]
fn gamepad_disconnect_deactivates_bound_button_action() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(Gamepad(GamepadButton::South));
    });

    let press = InputEvent {
        kind: InputEventKind::GamepadButton {
            gamepad,
            button: GamepadButton::South,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(map.fire());

    let disconnect = InputEvent {
        kind: InputEventKind::GamepadDisconnected { gamepad },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&disconnect);
    map.handle(&disconnect, &raw);
    map.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert!(!map.fire());
    assert!(map.fire_released());
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Fire { phase: Phase::Deactivated, timestamp }) if *timestamp == Duration::from_millis(3))
    );
}
