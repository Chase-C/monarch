use std::time::Duration;

use monarch_input::{
    Axis, AxisBinding1D, AxisBinding2D, AxisClamp2D, AxisCurve, AxisOptions1D, AxisOptions2D, AxisSource1D,
    AxisSource2D, DeltaBinding1D, DeltaBinding2D, DeltaOptions1D, DeltaOptions2D, DeltaSource1D, DeltaSource2D,
    GamepadAxisKind, GamepadId, GamepadStick, InputActions, InputEvent, InputEventKind, InputMap, InputState, Phase,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[vector(delta)]
    Look,
    #[axis(level)]
    Zoom,
    #[axis(delta)]
    Nudge,
    #[vector(level)]
    Movement,
}

fn motion(
    dx: f32,
    dy: f32,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::MouseMotion { dx, dy },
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
fn integrated_scalar_binding_processes_level_before_scaling_and_delta_options_after() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.nudge().bind(DeltaBinding1D::integrated(
            AxisBinding1D::new(
                AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
                AxisOptions1D::default().dead_zone(0.5),
            ),
            DeltaOptions1D::default().sensitivity(3.0),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.6));
    map.tick(Duration::from_millis(10), Duration::from_millis(500));

    assert!((map.nudge() - 0.3).abs() < 0.000_001, "got {}", map.nudge());
}

#[test]
fn integrated_vector_binding_scales_level_value_by_tick_dt() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::integrated(
            AxisBinding2D::new(AxisSource2D::stick(GamepadStick::Left), AxisOptions2D::default()),
            DeltaOptions2D::default(),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.5));
    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickY, -0.25));
    map.tick(Duration::from_millis(10), Duration::from_millis(20));

    assert_eq!(map.look(), [0.01, -0.005]);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Look { phase: Phase::Changed, value, timestamp }) if *value == [0.01, -0.005] && *timestamp == Duration::from_millis(10))
    );
}

#[test]
fn integrated_binding_uses_cached_level_sample_until_next_map_event_or_sync() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::integrated(
            AxisBinding2D::new(AxisSource2D::stick(GamepadStick::Left), AxisOptions2D::default()),
            DeltaOptions2D::default(),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 1.0));
    raw.handle(&axis(GamepadAxisKind::LeftStickX, 0.0));

    map.tick(Duration::from_millis(10), Duration::from_millis(20));

    assert_eq!(map.look(), [0.02, 0.0]);
}

#[test]
fn sync_refreshes_integrated_binding_cached_level_sample() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::integrated(
            AxisBinding2D::new(AxisSource2D::stick(GamepadStick::Left), AxisOptions2D::default()),
            DeltaOptions2D::default(),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 1.0));
    raw.handle(&axis(GamepadAxisKind::LeftStickX, 0.0));
    map.sync(&raw);

    map.tick(Duration::from_millis(10), Duration::from_millis(20));

    assert_eq!(map.look(), [0.0, 0.0]);
}

#[test]
fn zero_dt_integrated_binding_resolves_neutral_delta_without_event() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::integrated(
            AxisBinding2D::new(AxisSource2D::stick(GamepadStick::Left), AxisOptions2D::default()),
            DeltaOptions2D::default(),
        ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 1.0));
    map.tick(Duration::from_millis(10), Duration::ZERO);

    assert_eq!(map.look(), [0.0, 0.0]);
    assert!(map.events().next().is_none());
}

#[test]
fn differentiated_vector_binding_processes_delta_before_dividing_and_level_options_after() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisBinding2D::differentiated(
            DeltaBinding2D::new(
                DeltaSource2D::MouseDelta,
                DeltaOptions2D::default().curve(AxisCurve::Quadratic),
            ),
            AxisOptions2D::default().sensitivity(0.5),
        ));
    });

    handle(&mut raw, &mut map, motion(0.5, 0.0));
    map.tick(Duration::from_millis(10), Duration::from_millis(500));

    assert_eq!(map.movement(), [0.25, 0.0]);
}

#[test]
fn zero_dt_differentiated_binding_resolves_neutral_level_without_changed_event_after_active_value() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.zoom().bind(AxisBinding1D::differentiated(
            DeltaBinding1D::new(DeltaSource1D::MouseAxis(Axis::X), DeltaOptions1D::default()),
            AxisOptions1D::default(),
        ));
    });

    handle(&mut raw, &mut map, motion(0.01, 0.0));
    map.tick(Duration::from_millis(10), Duration::from_millis(20));
    assert_eq!(map.zoom(), 0.5);
    assert!(map.events().next().is_some());

    handle(&mut raw, &mut map, motion(4.0, 0.0));
    map.tick(Duration::from_millis(11), Duration::ZERO);

    assert_eq!(map.zoom(), 0.0);
    assert!(map.zoom().is_finite());
    assert!(map.events().next().is_none());
}

#[test]
fn zero_dt_differentiated_binding_resolves_neutral_level_without_changed_event() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.zoom().bind(AxisBinding1D::differentiated(
            DeltaBinding1D::new(DeltaSource1D::MouseAxis(Axis::X), DeltaOptions1D::default()),
            AxisOptions1D::default(),
        ));
    });

    handle(&mut raw, &mut map, motion(4.0, 0.0));
    map.tick(Duration::from_millis(10), Duration::ZERO);

    assert_eq!(map.zoom(), 0.0);
    assert!(map.zoom().is_finite());
    assert!(map.events().next().is_none());
}

#[test]
fn zero_dt_differentiated_binding_bypasses_outer_clamp_for_neutral_level() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.zoom().bind(AxisBinding1D::differentiated(
            DeltaBinding1D::new(DeltaSource1D::MouseAxis(Axis::X), DeltaOptions1D::default()),
            AxisOptions1D::default().clamp(0.5..=1.0),
        ));
    });

    handle(&mut raw, &mut map, motion(4.0, 0.0));
    map.tick(Duration::from_millis(10), Duration::ZERO);

    assert_eq!(map.zoom(), 0.0);
    assert!(map.zoom().is_finite());
    assert!(map.events().next().is_none());
}

#[test]
fn zero_dt_differentiated_vector_binding_bypasses_outer_clamp_for_neutral_level() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement().bind(AxisBinding2D::differentiated(
            DeltaBinding2D::new(DeltaSource2D::MouseDelta, DeltaOptions2D::default()),
            AxisOptions2D::default().clamp(AxisClamp2D::new(Some(0.5..=1.0), Some(0.5..=1.0))),
        ));
    });

    handle(&mut raw, &mut map, motion(4.0, 4.0));
    map.tick(Duration::from_millis(10), Duration::ZERO);

    assert_eq!(map.movement(), [0.0, 0.0]);
    assert!(map.movement()[0].is_finite());
    assert!(map.movement()[1].is_finite());
    assert!(map.events().next().is_none());
}

#[test]
fn zero_dt_mixed_axis_binding_emits_changed_when_source_binding_wins() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.zoom()
            .bind(AxisBinding1D::new(
                AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
                AxisOptions1D::default(),
            ))
            .bind(AxisBinding1D::differentiated(
                DeltaBinding1D::new(DeltaSource1D::MouseAxis(Axis::X), DeltaOptions1D::default()),
                AxisOptions1D::default(),
            ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.5));
    map.tick(Duration::from_millis(10), Duration::ZERO);

    assert_eq!(map.zoom(), 0.5);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Zoom { phase: Phase::Changed, value, timestamp }) if *value == 0.5 && *timestamp == Duration::from_millis(10))
    );
}

#[test]
fn zero_dt_mixed_vector_binding_emits_changed_when_source_binding_wins() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.movement()
            .bind(AxisBinding2D::new(
                AxisSource2D::stick(GamepadStick::Left),
                AxisOptions2D::default(),
            ))
            .bind(AxisBinding2D::differentiated(
                DeltaBinding2D::new(DeltaSource2D::MouseDelta, DeltaOptions2D::default()),
                AxisOptions2D::default(),
            ));
    });

    handle(&mut raw, &mut map, axis(GamepadAxisKind::LeftStickX, 0.5));
    map.tick(Duration::from_millis(10), Duration::ZERO);

    assert_eq!(map.movement(), [0.5, 0.0]);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Movement { phase: Phase::Changed, value, timestamp }) if *value == [0.5, 0.0] && *timestamp == Duration::from_millis(10))
    );
}

#[test]
fn differentiated_axis_binding_divides_delta_value_by_tick_dt() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.zoom().bind(AxisBinding1D::differentiated(
            DeltaBinding1D::new(DeltaSource1D::MouseAxis(Axis::Y), DeltaOptions1D::default()),
            AxisOptions1D::default(),
        ));
    });

    handle(&mut raw, &mut map, motion(0.0, 4.0));
    map.tick(Duration::from_millis(10), Duration::from_millis(20));

    assert_eq!(map.zoom(), 1.0);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Zoom { phase: Phase::Changed, value, timestamp }) if *value == 1.0 && *timestamp == Duration::from_millis(10))
    );
}
