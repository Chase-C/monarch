use std::time::Duration;

use monarch_input::{
    Axis, AxisSource1D, AxisSource2D, GamepadAxisKind, GamepadId, GamepadStick, GamepadTrigger, Hysteresis,
    InputActions, InputEvent, InputEventKind, InputMap, InputState, KeyCode, Phase, SustainedButtonInput,
    key as key_input, trigger as trigger_input,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Fire,
    #[trigger]
    Throttle,
    #[axis(level)]
    Steering,
}

fn trigger(value: f32) -> InputEvent {
    InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad: GamepadId(1),
            axis: GamepadAxisKind::RightTrigger,
            value,
        },
        timestamp: Duration::from_millis(1),
    }
}

fn axis(
    axis: GamepadAxisKind,
    value: f32,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad: GamepadId(1),
            axis,
            value,
        },
        timestamp: Duration::from_millis(1),
    }
}

fn key(
    code: KeyCode,
    pressed: bool,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key { code, pressed },
        timestamp: Duration::from_millis(1),
    }
}

fn handle(
    raw: &mut InputState,
    map: &mut InputMap<Action>,
    event: InputEvent,
) {
    raw.handle(&event);
    map.handle(&event, raw);
}

#[test]
fn trigger_threshold_activates_above_press_and_releases_at_or_below_release() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(SustainedButtonInput::threshold(
            GamepadTrigger::Right,
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, trigger(0.5));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(!map.fire());

    handle(&mut raw, &mut map, trigger(0.51));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(map.fire());

    handle(&mut raw, &mut map, trigger(0.45));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert!(map.fire());

    handle(&mut raw, &mut map, trigger(0.4));
    map.tick(Duration::from_millis(5), Duration::from_millis(1));
    assert!(!map.fire());
}

#[test]
fn trigger_threshold_accepts_fluent_trigger_input_options() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(SustainedButtonInput::threshold(
            trigger_input(GamepadTrigger::Right).dead_zone(0.25),
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, trigger(0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(!map.fire());

    handle(&mut raw, &mut map, trigger(0.65));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(map.fire());
}

#[test]
fn reset_then_sync_deactivates_thresholded_button_on_next_tick() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(SustainedButtonInput::threshold(
            GamepadTrigger::Right,
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, trigger(0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(map.fire());

    raw.reset();
    map.sync(&raw);
    map.tick(Duration::from_millis(3), Duration::from_millis(1));

    assert!(!map.fire());
    assert!(map.fire_released());
    assert!(matches!(
        map.events().next(),
        Some(ActionEvent::Fire { phase: Phase::Deactivated, timestamp }) if *timestamp == Duration::from_millis(3)
    ));
}

#[test]
fn reused_thresholded_source_descriptor_has_independent_state_per_map() {
    let mut raw = InputState::new();
    let source = SustainedButtonInput::threshold(GamepadTrigger::Right, Hysteresis::new(0.5, 0.4));
    let mut first = InputMap::<Action>::new(|m| {
        m.fire().bind(source.clone());
    });
    let mut second = InputMap::<Action>::new(|m| {
        m.fire().bind(source);
    });

    let high = trigger(0.6);
    raw.handle(&high);
    first.handle(&high, &raw);
    first.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(first.fire());
    assert!(!second.fire());

    let middle = trigger(0.45);
    raw.handle(&middle);
    first.handle(&middle, &raw);
    second.handle(&middle, &raw);
    first.tick(Duration::from_millis(3), Duration::from_millis(1));
    second.tick(Duration::from_millis(3), Duration::from_millis(1));

    assert!(first.fire());
    assert!(!second.fire());
}

#[test]
fn thresholded_button_source_emits_normal_discrete_events() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(SustainedButtonInput::threshold(
            GamepadTrigger::Right,
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, trigger(0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(matches!(
        map.events().next(),
        Some(ActionEvent::Fire { phase: Phase::Activated, timestamp }) if *timestamp == Duration::from_millis(1)
    ));

    handle(&mut raw, &mut map, trigger(0.4));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(matches!(
        map.events().next(),
        Some(ActionEvent::Fire { phase: Phase::Deactivated, timestamp }) if *timestamp == Duration::from_millis(1)
    ));
}

#[test]
fn thresholded_button_source_widened_to_trigger_contributes_binary_output() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(SustainedButtonInput::threshold(
            GamepadTrigger::Right,
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, trigger(0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.throttle(), 1.0);

    handle(&mut raw, &mut map, trigger(0.45));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert_eq!(map.throttle(), 1.0);

    handle(&mut raw, &mut map, trigger(0.4));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.0);
}

#[test]
fn thresholded_button_source_widened_to_axis_contributes_binary_output() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(SustainedButtonInput::threshold(
            GamepadTrigger::Right,
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, trigger(0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.steering(), 1.0);

    handle(&mut raw, &mut map, trigger(0.4));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert_eq!(map.steering(), 0.0);
}

#[test]
fn hysteresis_constructor_exposes_valid_thresholds_and_rejects_invalid_values() {
    let hysteresis = Hysteresis::new(0.5, 0.4);
    assert_eq!(hysteresis.press(), 0.5);
    assert_eq!(hysteresis.release(), 0.4);

    assert!(std::panic::catch_unwind(|| Hysteresis::new(f32::NAN, 0.4)).is_err());
    assert!(std::panic::catch_unwind(|| Hysteresis::new(0.5, f32::INFINITY)).is_err());
    assert!(std::panic::catch_unwind(|| Hysteresis::new(-0.1, 0.0)).is_err());
    assert!(std::panic::catch_unwind(|| Hysteresis::new(0.4, 0.5)).is_err());
}

#[test]
fn thresholded_button_binding_updates_even_when_earlier_binding_keeps_action_active() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire()
            .bind(key_input(KeyCode::Space))
            .bind(SustainedButtonInput::threshold(
                GamepadTrigger::Right,
                Hysteresis::new(0.5, 0.4),
            ));
    });

    handle(&mut raw, &mut map, key(KeyCode::Space, true));
    handle(&mut raw, &mut map, trigger(0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(map.fire());

    handle(&mut raw, &mut map, trigger(0.45));
    handle(&mut raw, &mut map, key(KeyCode::Space, false));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(map.fire());
}

#[test]
fn thresholded_1d_axis_compares_absolute_value() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(SustainedButtonInput::threshold(
            AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, -0.6));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(map.fire());

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, -0.45));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(map.fire());

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, -0.4));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert!(!map.fire());
}

#[test]
fn thresholded_2d_axis_compares_vector_magnitude() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.fire().bind(SustainedButtonInput::threshold(
            AxisSource2D::stick(GamepadStick::Left),
            Hysteresis::new(0.5, 0.4),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.3));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.4));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(!map.fire());

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.31));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.4));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(map.fire());

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.24));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.32));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert!(!map.fire());
}
