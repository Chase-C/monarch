use std::time::Duration;

use monarch_input::{InputActions, InputEvent, InputEventKind, InputMap, InputState, Key, KeyCode, Phase};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Jump,
}

#[test]
fn discrete_press_accessors_and_events_follow_ticks() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().bind(Key(KeyCode::Space));
    });

    let press = InputEvent { kind: InputEventKind::Key { code: KeyCode::Space, pressed: true }, timestamp: Duration::from_millis(7) };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(8), Duration::from_millis(1));

    assert!(map.jump());
    assert!(map.jump_pressed());
    assert!(!map.jump_released());
    assert_eq!(map.events().count(), 1);
    assert_eq!(map.events().count(), 1);
    assert!(matches!(map.events().next(), Some(ActionEvent::Jump { phase: Phase::Activated, timestamp }) if *timestamp == Duration::from_millis(7)));

    map.tick(Duration::from_millis(9), Duration::from_millis(1));
    assert!(map.jump());
    assert!(!map.jump_pressed());
    assert!(map.events().next().is_none());

    let release = InputEvent { kind: InputEventKind::Key { code: KeyCode::Space, pressed: false }, timestamp: Duration::from_millis(12) };
    raw.handle(&release);
    map.handle(&release, &raw);
    map.tick(Duration::from_millis(13), Duration::from_millis(1));

    assert!(!map.jump());
    assert!(!map.jump_pressed());
    assert!(map.jump_released());
    assert!(matches!(map.events().next(), Some(ActionEvent::Jump { phase: Phase::Deactivated, timestamp }) if *timestamp == Duration::from_millis(12)));
}

#[test]
fn events_false_suppresses_public_events_but_not_values_or_edges() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().events(false).bind(Key(KeyCode::Space));
    });
    let press = InputEvent { kind: InputEventKind::Key { code: KeyCode::Space, pressed: true }, timestamp: Duration::from_millis(1) };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert!(map.jump());
    assert!(map.jump_pressed());
    assert!(map.events().next().is_none());
}
