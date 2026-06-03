use std::time::Duration;

use monarch_input::{
    Axis, AxisCurve, DeltaBinding1D, DeltaBinding2D, DeltaOptions1D, DeltaOptions2D, DeltaSource1D, DeltaSource2D,
    InputActions, InputEvent, InputEventKind, InputMap, InputState, Phase,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[vector(delta)]
    Look,
    #[axis(delta)]
    Zoom,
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

fn scroll(
    dx: f32,
    dy: f32,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Scroll { dx, dy },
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
fn mouse_motion_accumulates_into_vector_delta_action() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaSource2D::MouseDelta);
    });

    handle(&mut raw, &mut map, motion(3.0, -2.0));
    handle(&mut raw, &mut map, motion(1.0, 0.5));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.look(), [4.0, -1.5]);
    assert_eq!(map.look_x(), 4.0);
    assert_eq!(map.look_y(), -1.5);
    assert_eq!(map.look_magnitude(), (4.0_f32 * 4.0 + 1.5 * 1.5).sqrt());
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Look { phase: Phase::Changed, value, timestamp }) if *value == [4.0, -1.5] && *timestamp == Duration::from_millis(2))
    );
}

#[test]
fn map_that_does_not_receive_motion_does_not_backfill_from_input_state() {
    let mut raw = InputState::new();
    let mut active = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaSource2D::MouseDelta);
    });
    let mut inactive = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaSource2D::MouseDelta);
    });

    let event = motion(6.0, 2.0);
    raw.handle(&event);
    active.handle(&event, &raw);
    active.tick(Duration::from_millis(2), Duration::from_millis(1));
    inactive.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(active.look(), [6.0, 2.0]);
    assert_eq!(inactive.look(), [0.0, 0.0]);
    assert!(inactive.events().next().is_none());
}

#[test]
fn idle_tick_after_motion_resolves_neutral_without_stopped_motion_event() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaSource2D::MouseDelta);
    });

    handle(&mut raw, &mut map, motion(2.0, 1.0));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.look(), [2.0, 1.0]);
    assert!(map.events().next().is_some());

    map.tick(Duration::from_millis(3), Duration::from_millis(1));

    assert_eq!(map.look(), [0.0, 0.0]);
    assert!(map.events().next().is_none());
}

#[test]
fn scalar_delta_options_apply_min_filter_curve_sensitivity_and_inversion() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.zoom().bind(DeltaBinding1D::new(
            DeltaSource1D::ScrollAxis(Axis::Y),
            DeltaOptions1D::default()
                .min_filter(0.1)
                .curve(AxisCurve::Quadratic)
                .sensitivity(2.0)
                .invert(true),
        ));
    });

    handle(&mut raw, &mut map, scroll(0.0, 0.05));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.zoom(), 0.0);
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, scroll(0.0, 0.6));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));

    assert!((map.zoom() + 0.72).abs() < 0.000_001, "got {}", map.zoom());
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Zoom { phase: Phase::Changed, value, timestamp }) if (*value + 0.72).abs() < 0.000_001 && *timestamp == Duration::from_millis(3))
    );
}

#[test]
fn vector_delta_options_apply_curve_to_magnitude_then_sensitivity_and_inversion() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::new(
            DeltaSource2D::MouseDelta,
            DeltaOptions2D::default()
                .min_filter(1.0)
                .curve(AxisCurve::Quadratic)
                .sensitivity(0.5)
                .invert_y(true),
        ));
    });

    handle(&mut raw, &mut map, motion(3.0, 4.0));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert!((map.look_x() - 7.5).abs() < 0.000_001, "got {}", map.look_x());
    assert!((map.look_y() + 10.0).abs() < 0.000_001, "got {}", map.look_y());
}

#[test]
fn multiple_vector_delta_bindings_choose_largest_motion_instead_of_summing() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaSource2D::MouseDelta).bind(DeltaSource2D::Scroll);
    });

    handle(&mut raw, &mut map, motion(5.0, 0.0));
    handle(&mut raw, &mut map, scroll(0.0, 3.0));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.look(), [5.0, 0.0]);
}

#[test]
fn vector_delta_changed_events_use_strict_threshold_and_skip_idle_frames() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::new(
            DeltaSource2D::MouseDelta,
            DeltaOptions2D::default().threshold(5.0),
        ));
    });

    handle(&mut raw, &mut map, motion(3.0, 4.0));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.look(), [3.0, 4.0]);
    assert!(map.events().next().is_none());

    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert_eq!(map.look(), [0.0, 0.0]);
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, motion(0.0, 5.01));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Look { phase: Phase::Changed, value, timestamp }) if *value == [0.0, 5.01] && *timestamp == Duration::from_millis(4))
    );
}

#[test]
fn delta_actions_with_no_bindings_resolve_to_neutral() {
    let mut map = InputMap::<Action>::new(|_| {});

    map.tick(Duration::from_millis(1), Duration::from_millis(1));

    assert_eq!(map.zoom(), 0.0);
    assert_eq!(map.look(), [0.0, 0.0]);
    assert!(map.events().next().is_none());
}

#[test]
fn vector_delta_source_can_compose_mouse_and_scroll_axes() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaSource2D::vector(
            DeltaSource1D::MouseAxis(Axis::X),
            DeltaSource1D::ScrollAxis(Axis::Y),
        ));
    });

    handle(&mut raw, &mut map, motion(2.0, 99.0));
    handle(&mut raw, &mut map, scroll(88.0, -3.0));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.look(), [2.0, -3.0]);
}
