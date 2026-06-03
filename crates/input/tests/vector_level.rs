use std::time::Duration;

use monarch_input::{
    AxisBinding2D, AxisCurve, AxisOptions2D, AxisSource2D, DeadZone2D, GamepadAxisKind, GamepadId, GamepadStick,
    InputActions, InputEvent, InputEventKind, InputMap, InputState, KeyCode, Phase,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[vector(level)]
    Movement,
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

fn handle(
    raw: &mut InputState,
    map: &mut InputMap<Action>,
    event: InputEvent,
) {
    raw.handle(&event);
    map.handle(&event, raw);
}

#[test]
fn wasd_diagonal_updates_vector_component_and_magnitude_accessors() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisSource2D::wasd());
    });

    handle(&mut raw, &mut map, key(KeyCode::W, true));
    handle(&mut raw, &mut map, key(KeyCode::D, true));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.movement(), [1.0, 1.0]);
    assert_eq!(map.movement_x(), 1.0);
    assert_eq!(map.movement_y(), 1.0);
    assert_eq!(map.movement_magnitude(), 2.0_f32.sqrt());
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Movement { phase: Phase::Changed, value, timestamp }) if *value == [1.0, 1.0] && *timestamp == Duration::from_millis(2))
    );
}

#[test]
fn normalize_caps_wasd_diagonal_magnitude() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisBinding2D::new(
            AxisSource2D::wasd(),
            AxisOptions2D::default().normalize(true),
        ));
    });

    handle(&mut raw, &mut map, key(KeyCode::W, true));
    handle(&mut raw, &mut map, key(KeyCode::D, true));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    let expected = 1.0 / 2.0_f32.sqrt();
    assert!((map.movement_x() - expected).abs() < 0.000_001);
    assert!((map.movement_y() - expected).abs() < 0.000_001);
    assert!((map.movement_magnitude() - 1.0).abs() < 0.000_001);
}

#[test]
fn stick_binding_resolves_signed_x_y_values() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisSource2D::stick(GamepadStick::Left));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, -0.25));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.75));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.movement(), [-0.25, 0.75]);
}

#[test]
fn custom_stick_binding_resolves_separate_x_y_axes() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisSource2D::stick(GamepadStick::Other(7)));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::OtherStickX(7), -0.25));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::OtherStickY(7), 0.75));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.movement(), [-0.25, 0.75]);
}

#[test]
fn per_axis_dead_zone_curves_preserve_vector_direction() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisBinding2D::new(
            AxisSource2D::stick(GamepadStick::Left),
            AxisOptions2D::default()
                .dead_zone(DeadZone2D::per_axis(0.0))
                .curve(AxisCurve::Quadratic),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.3));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.4));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert!((map.movement_x() - 0.15).abs() < 0.000_001);
    assert!((map.movement_y() - 0.2).abs() < 0.000_001);
}

#[test]
fn vector_arbitration_uses_highest_magnitude_and_declaration_order_ties() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement()
            .bind(AxisSource2D::stick(GamepadStick::Left))
            .bind(AxisSource2D::stick(GamepadStick::Right));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.4));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::RightStickX, -0.8));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.movement(), [-0.8, 0.0]);

    let mut tied = InputMap::<Action>::new(|m| {
        m.movement()
            .bind(AxisSource2D::stick(GamepadStick::Left))
            .bind(AxisSource2D::stick(GamepadStick::Right));
    });
    handle(&mut raw, &mut tied, axis(GamepadAxisKind::LeftStickX, 0.5));
    handle(&mut raw, &mut tied, axis(GamepadAxisKind::RightStickX, -0.5));
    tied.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert_eq!(tied.movement(), [0.5, 0.0]);
}

#[test]
fn changed_events_use_tick_timestamps_and_euclidean_threshold() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisBinding2D::new(
            AxisSource2D::stick(GamepadStick::Left),
            AxisOptions2D::default().threshold(0.25),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.3));
    map.tick(Duration::from_millis(10), Duration::from_millis(1));
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Movement { phase: Phase::Changed, value, timestamp }) if *value == [0.3, 0.0] && *timestamp == Duration::from_millis(10))
    );

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.2));
    map.tick(Duration::from_millis(20), Duration::from_millis(1));
    assert_eq!(map.movement(), [0.3, 0.2]);
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, 0.5));
    map.tick(Duration::from_millis(30), Duration::from_millis(1));
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Movement { phase: Phase::Changed, value, timestamp }) if *value == [0.3, 0.5] && *timestamp == Duration::from_millis(30))
    );
}

#[test]
fn vector_actions_with_no_bindings_resolve_to_zero() {
    let mut map = InputMap::<Action>::new(|_| {});

    map.tick(Duration::from_millis(1), Duration::from_millis(1));

    assert_eq!(map.movement(), [0.0, 0.0]);
}
