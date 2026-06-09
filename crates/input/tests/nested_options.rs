use std::time::Duration;

use monarch_input::{
    Axis, AxisInput1D, AxisInput2D, DeadZone2D, GamepadAxisKind, GamepadId, GamepadStick, GamepadTrigger, InputActions,
    InputEvent, InputEventKind, InputMap, InputState, TriggerInput, stick_axis, trigger,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[axis(level)]
    Steering,
    #[trigger]
    Throttle,
    #[vector(level)]
    Movement,
}

fn axis_event(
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

#[test]
fn composed_axis_applies_nested_trigger_dead_zone_before_subtraction() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(AxisInput1D::axis(
            trigger(GamepadTrigger::Left).dead_zone(0.25),
            trigger(GamepadTrigger::Right),
        ));
    });

    let event = axis_event(GamepadAxisKind::LeftTrigger, 0.3);
    raw.handle(&event);
    map.handle(&event, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    // (0.3 - 0.25) / (1.0 - 0.25) = 0.05 / 0.75
    let expected = 0.05 / 0.75;
    assert!(
        (map.steering() - expected).abs() < 1e-5,
        "expected {expected}, got {}",
        map.steering()
    );
}

#[test]
fn vector_applies_nested_axis_dead_zone_per_component() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisInput2D::vector(
            stick_axis(GamepadStick::Left, Axis::X).dead_zone(0.1),
            stick_axis(GamepadStick::Left, Axis::Y),
        ));
    });

    raw.handle(&axis_event(GamepadAxisKind::LeftStickX, 0.55));
    raw.handle(&axis_event(GamepadAxisKind::LeftStickY, 0.4));
    map.handle(&axis_event(GamepadAxisKind::LeftStickX, 0.55), &raw);
    map.handle(&axis_event(GamepadAxisKind::LeftStickY, 0.4), &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    // X: (0.55 - 0.1) / 0.9 = 0.5; Y: unchanged at 0.4
    assert!((map.movement_x() - 0.5).abs() < 1e-5, "got {}", map.movement_x());
    assert!((map.movement_y() - 0.4).abs() < 1e-5, "got {}", map.movement_y());
}

#[test]
fn positive_half_applies_nested_axis_dead_zone_before_rectification() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(TriggerInput::positive_half(
            stick_axis(GamepadStick::Left, Axis::X).dead_zone(0.2),
        ));
    });

    let event = axis_event(GamepadAxisKind::LeftStickX, 0.7);
    raw.handle(&event);
    map.handle(&event, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    // Axis dead zone: (0.7 - 0.2) / 0.8 = 0.625, then rectified positive half.
    let expected = 0.625;
    assert!(
        (map.throttle() - expected).abs() < 1e-5,
        "expected {expected}, got {}",
        map.throttle()
    );
}

#[test]
fn nested_and_outer_axis_options_compose_in_order() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(
            AxisInput2D::vector(
                stick_axis(GamepadStick::Left, Axis::X).dead_zone(0.1),
                stick_axis(GamepadStick::Left, Axis::Y),
            )
            .dead_zone(DeadZone2D::per_axis(0.0))
            .sensitivity(2.0),
        );
    });

    raw.handle(&axis_event(GamepadAxisKind::LeftStickX, 0.55));
    raw.handle(&axis_event(GamepadAxisKind::LeftStickY, 0.55));
    map.handle(&axis_event(GamepadAxisKind::LeftStickX, 0.55), &raw);
    map.handle(&axis_event(GamepadAxisKind::LeftStickY, 0.55), &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    // Per-component dead zone first: (0.55 - 0.1) / 0.9 = 0.5, then outer sensitivity: 1.0.
    assert!((map.movement_x() - 1.0).abs() < 1e-5, "got {}", map.movement_x());
    assert!((map.movement_y() - 1.0).abs() < 1e-5, "got {}", map.movement_y());
}
