use std::time::Duration;

use monarch_input::{
    Axis, ButtonSource, DeltaSource1D, DeltaSource2D, InputActions, InputEvent, InputEventKind, InputMap, InputState,
    Phase,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Next,
    #[discrete]
    Previous,
}

fn scroll(
    dx: f32,
    dy: f32,
    timestamp: u64,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Scroll { dx, dy },
        timestamp: Duration::from_millis(timestamp),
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

fn event_phases(map: &InputMap<Action>) -> Vec<Phase> {
    map.events()
        .map(|event| match event {
            ActionEvent::Next { phase, .. } => *phase,
            ActionEvent::Previous { phase, .. } => *phase,
        })
        .collect()
}

fn event_names(map: &InputMap<Action>) -> Vec<&'static str> {
    map.events()
        .map(|event| match event {
            ActionEvent::Next { .. } => "next",
            ActionEvent::Previous { .. } => "previous",
        })
        .collect()
}

#[test]
fn scroll_delta_emits_momentary_step_pair_when_threshold_crosses() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.next()
            .bind(ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0));
    });

    handle(&mut raw, &mut map, scroll(0.0, 0.4, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(!map.next());
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, scroll(0.0, 0.6, 3));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert!(!map.next());
    assert!(map.next_pressed());
    assert!(map.next_released());
    let events: Vec<_> = map.events().collect();
    assert_eq!(events.len(), 2);
    assert!(
        matches!(events[0], ActionEvent::Next { phase: Phase::Activated, timestamp } if *timestamp == Duration::from_millis(3))
    );
    assert!(
        matches!(events[1], ActionEvent::Next { phase: Phase::Deactivated, timestamp } if *timestamp == Duration::from_millis(3))
    );
}

#[test]
fn large_delta_event_emits_all_steps_and_preserves_remainder() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.next()
            .bind(ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0));
    });

    handle(&mut raw, &mut map, scroll(0.0, 2.5, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(
        event_phases(&map),
        vec![
            Phase::Activated,
            Phase::Deactivated,
            Phase::Activated,
            Phase::Deactivated,
        ]
    );

    handle(&mut raw, &mut map, scroll(0.0, 0.4, 3));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, scroll(0.0, 0.1, 5));
    map.tick(Duration::from_millis(6), Duration::from_millis(1));
    assert_eq!(event_phases(&map), vec![Phase::Activated, Phase::Deactivated]);
}

#[test]
fn positive_and_negative_half_support_directional_steps() {
    let mut raw = InputState::new();
    let scroll_y = DeltaSource1D::ScrollAxis(Axis::Y);
    let mut map = InputMap::<Action>::new(|m| {
        m.next().bind(ButtonSource::per_step(
            DeltaSource1D::positive_half(scroll_y.clone()),
            1.0,
        ));
        m.previous()
            .bind(ButtonSource::per_step(DeltaSource1D::negative_half(scroll_y), 1.0));
    });

    handle(&mut raw, &mut map, scroll(0.0, 1.0, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(event_names(&map), vec!["next", "next"]);

    handle(&mut raw, &mut map, scroll(0.0, -1.0, 3));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert_eq!(event_names(&map), vec!["previous", "previous"]);
}

#[test]
fn reused_per_step_descriptor_has_independent_accumulators_per_map() {
    let mut raw = InputState::new();
    let source = ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0);
    let mut first = InputMap::<Action>::new(|m| {
        m.next().bind(source.clone());
    });
    let mut second = InputMap::<Action>::new(|m| {
        m.next().bind(source);
    });

    let partial = scroll(0.0, 0.6, 1);
    raw.handle(&partial);
    first.handle(&partial, &raw);
    first.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(first.events().next().is_none());

    let crossing = scroll(0.0, 0.4, 3);
    raw.handle(&crossing);
    first.handle(&crossing, &raw);
    second.handle(&crossing, &raw);
    first.tick(Duration::from_millis(4), Duration::from_millis(1));
    second.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert_eq!(event_phases(&first), vec![Phase::Activated, Phase::Deactivated]);
    assert!(second.events().next().is_none());
}

#[test]
fn clear_pending_clears_partial_per_step_accumulation() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.next()
            .bind(ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0));
    });

    handle(&mut raw, &mut map, scroll(0.0, 0.6, 1));
    map.clear_pending();
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    handle(&mut raw, &mut map, scroll(0.0, 0.4, 3));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert!(map.events().next().is_none());
    assert!(!map.next_pressed());
    assert!(!map.next_released());
}

#[test]
fn vector_delta_source_can_drive_per_step_button() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.next().bind(ButtonSource::per_step(DeltaSource2D::Scroll, 5.0));
    });

    handle(&mut raw, &mut map, scroll(3.0, 4.0, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(event_phases(&map), vec![Phase::Activated, Phase::Deactivated]);
    assert!(!map.next());
}

#[test]
fn per_step_threshold_must_be_finite_and_positive() {
    assert!(
        std::panic::catch_unwind(|| {
            ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 0.0);
        })
        .is_err()
    );
    assert!(
        std::panic::catch_unwind(|| {
            ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), -1.0);
        })
        .is_err()
    );
    assert!(
        std::panic::catch_unwind(|| {
            ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), f32::NAN);
        })
        .is_err()
    );
    assert!(
        std::panic::catch_unwind(|| {
            ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), f32::INFINITY);
        })
        .is_err()
    );
}
