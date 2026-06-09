use std::time::Duration;

use monarch_input::{
    GamepadAxisKind, GamepadId, GamepadTrigger, InputActions, InputEvent, InputEventKind, InputMap, InputState,
    KeyCode, Phase, TriggerBinding, TriggerOptions, key,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Jump,
    #[trigger]
    Throttle,
}

#[test]
fn gamepad_trigger_updates_accessor_and_emits_changed_on_tick() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.jump().bind(key(KeyCode::Space));
        m.throttle().bind(GamepadTrigger::Right);
    });

    let trigger = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::RightTrigger,
            value: 0.5,
        },
        timestamp: Duration::from_millis(7),
    };
    raw.handle(&trigger);
    map.handle(&trigger, &raw);
    map.tick(Duration::from_millis(8), Duration::from_millis(1));

    assert_eq!(map.throttle(), 0.5);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Throttle { phase: Phase::Changed, value, timestamp }) if *value == 0.5 && *timestamp == Duration::from_millis(8))
    );
}

#[test]
fn widened_button_source_reads_one_while_held_and_zero_after_release() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(key(KeyCode::W));
    });

    let press = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::W,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.throttle(), 1.0);

    let release = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::W,
            pressed: false,
        },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&release);
    map.handle(&release, &raw);
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.0);

    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(5), Duration::from_millis(1));
    assert_eq!(map.throttle(), 1.0);

    raw.reset();
    map.sync(&raw);
    map.tick(Duration::from_millis(6), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.0);
}

#[test]
fn trigger_changed_events_are_thresholded_and_coalesced_per_tick() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(TriggerBinding::new(
            GamepadTrigger::Right,
            TriggerOptions::default().threshold(0.1),
        ));
    });

    for value in [0.2, 0.4] {
        let event = InputEvent {
            kind: InputEventKind::GamepadAxis {
                gamepad,
                axis: GamepadAxisKind::RightTrigger,
                value,
            },
            timestamp: Duration::from_millis(1),
        };
        raw.handle(&event);
        map.handle(&event, &raw);
    }
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.throttle(), 0.4);
    assert_eq!(map.events().count(), 1);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Throttle { phase: Phase::Changed, value, timestamp }) if *value == 0.4 && *timestamp == Duration::from_millis(2))
    );

    let small_change = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::RightTrigger,
            value: 0.45,
        },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&small_change);
    map.handle(&small_change, &raw);
    map.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert_eq!(map.throttle(), 0.45);
    assert!(map.events().next().is_none());
}

#[test]
fn trigger_events_false_suppresses_events_but_not_accessor_updates() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().events(false).bind(GamepadTrigger::Right);
    });

    let event = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::RightTrigger,
            value: 0.75,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&event);
    map.handle(&event, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    assert_eq!(map.throttle(), 0.75);
    assert!(map.events().next().is_none());
}

#[test]
fn trigger_options_process_values_in_pipeline_order() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(TriggerBinding::new(
            GamepadTrigger::Right,
            TriggerOptions::default()
                .dead_zone(0.1)
                .curve(monarch_input::AxisCurve::Quadratic)
                .sensitivity(2.0),
        ));
    });

    let event = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::RightTrigger,
            value: 0.6,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&event);
    map.handle(&event, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    // Pipeline: dead zone -> curve -> sensitivity.
    // remapped = (0.6 - 0.1) / 0.9 = 5/9; quadratic = 25/81; sensitivity = 50/81.
    // Reordering sensitivity before curve would yield 1.0 instead.
    let expected = 50.0 / 81.0;
    assert!((map.throttle() - expected).abs() < 1e-5, "got {}", map.throttle());
}

#[test]
fn trigger_options_reject_overlapping_dead_zones_when_configured() {
    assert!(
        std::panic::catch_unwind(|| {
            let _ = TriggerOptions::default().dead_zone(0.8).outer_dead_zone(0.3);
        })
        .is_err()
    );
    assert!(
        std::panic::catch_unwind(|| {
            let _ = TriggerOptions::default().outer_dead_zone(0.3).dead_zone(0.8);
        })
        .is_err()
    );
}

#[test]
fn gamepad_disconnect_reevaluates_trigger_and_emits_changed_when_threshold_crossed() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(GamepadTrigger::Right);
    });

    let press = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::RightTrigger,
            value: 0.5,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.5);
    assert!(map.events().next().is_some());

    let disconnect = InputEvent {
        kind: InputEventKind::GamepadDisconnected { gamepad },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&disconnect);
    map.handle(&disconnect, &raw);
    map.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert_eq!(map.throttle(), 0.0);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Throttle { phase: Phase::Changed, value, timestamp }) if *value == 0.0 && *timestamp == Duration::from_millis(4))
    );
}

#[test]
fn trigger_bindings_resolve_highest_value_and_keep_declaration_order_ties() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(GamepadTrigger::Left).bind(GamepadTrigger::Right);
    });

    for (axis, value) in [
        (GamepadAxisKind::LeftTrigger, 0.3),
        (GamepadAxisKind::RightTrigger, 0.8),
    ] {
        let event = InputEvent {
            kind: InputEventKind::GamepadAxis { gamepad, axis, value },
            timestamp: Duration::from_millis(1),
        };
        raw.handle(&event);
        map.handle(&event, &raw);
    }
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.8);

    let mut tied = InputMap::<Action>::new(|m| {
        m.throttle()
            .bind(TriggerBinding::new(
                GamepadTrigger::Left,
                TriggerOptions::default().threshold(0.6),
            ))
            .bind(TriggerBinding::new(
                GamepadTrigger::Right,
                TriggerOptions::default().threshold(0.01),
            ));
    });
    for (axis, value) in [
        (GamepadAxisKind::LeftTrigger, 0.5),
        (GamepadAxisKind::RightTrigger, 0.5),
    ] {
        let event = InputEvent {
            kind: InputEventKind::GamepadAxis { gamepad, axis, value },
            timestamp: Duration::from_millis(3),
        };
        raw.handle(&event);
        tied.handle(&event, &raw);
    }
    tied.tick(Duration::from_millis(4), Duration::from_millis(1));

    assert_eq!(tied.throttle(), 0.5);
    assert!(tied.events().next().is_none());
}
