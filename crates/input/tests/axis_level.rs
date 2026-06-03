use std::time::Duration;

use monarch_input::{
    Axis, AxisBinding1D, AxisCurve, AxisOptions1D, AxisSource1D, GamepadAxisKind, GamepadId, GamepadStick,
    GamepadTrigger, InputActions, InputEvent, InputEventKind, InputMap, InputState, Key, KeyCode, Phase, TriggerSource,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[axis(level)]
    Steering,
    #[trigger]
    Throttle,
}

#[test]
fn gamepad_stick_axis_updates_accessor_and_emits_changed_on_tick() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(AxisSource1D::stick_axis(GamepadStick::Left, Axis::X));
    });

    let event = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: -0.5,
        },
        timestamp: Duration::from_millis(7),
    };
    raw.handle(&event);
    map.handle(&event, &raw);
    map.tick(Duration::from_millis(8), Duration::from_millis(1));

    assert_eq!(map.steering(), -0.5);
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Steering { phase: Phase::Changed, value, timestamp }) if *value == -0.5 && *timestamp == Duration::from_millis(8))
    );
}

#[test]
fn composed_axis_source_resolves_positive_negative_and_neutral() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(AxisSource1D::axis(Key(KeyCode::D), Key(KeyCode::A)));
    });

    let press_d = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::D,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&press_d);
    map.handle(&press_d, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.steering(), 1.0);

    let release_d = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::D,
            pressed: false,
        },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&release_d);
    map.handle(&release_d, &raw);
    let press_a = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::A,
            pressed: true,
        },
        timestamp: Duration::from_millis(4),
    };
    raw.handle(&press_a);
    map.handle(&press_a, &raw);
    map.tick(Duration::from_millis(5), Duration::from_millis(1));
    assert_eq!(map.steering(), -1.0);

    let release_a = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::A,
            pressed: false,
        },
        timestamp: Duration::from_millis(6),
    };
    raw.handle(&release_a);
    map.handle(&release_a, &raw);
    map.tick(Duration::from_millis(7), Duration::from_millis(1));
    assert_eq!(map.steering(), 0.0);
}

#[test]
fn button_and_trigger_sources_bind_to_axis_action_by_widening() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(Key(KeyCode::D)).bind(GamepadTrigger::Left);
    });

    let key = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::D,
            pressed: true,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&key);
    map.handle(&key, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.steering(), 1.0);

    let key_release = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::D,
            pressed: false,
        },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&key_release);
    map.handle(&key_release, &raw);
    let trigger = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftTrigger,
            value: 0.6,
        },
        timestamp: Duration::from_millis(4),
    };
    raw.handle(&trigger);
    map.handle(&trigger, &raw);
    map.tick(Duration::from_millis(5), Duration::from_millis(1));
    assert_eq!(map.steering(), 0.6);
}

#[test]
fn axis_options_process_values_in_pipeline_order() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(AxisBinding1D::new(
            AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
            AxisOptions1D::default()
                .dead_zone(0.1)
                .outer_dead_zone(0.2)
                .curve(AxisCurve::Quadratic)
                .sensitivity(2.0)
                .invert(true)
                .clamp(-0.5..=0.25),
        ));
    });

    let event = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: 0.6,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&event);
    map.handle(&event, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    // Pipeline: dead zone -> outer dead zone -> curve -> sensitivity -> invert -> user clamp -> output clamp.
    // remapped = (0.6 - 0.1) / 0.7 = 5/7; quadratic = 25/49; sensitivity = 50/49;
    // inversion makes it negative, then the user clamp raises it to -0.5.
    assert_eq!(map.steering(), -0.5);

    let mut clamped = InputMap::<Action>::new(|m| {
        m.steering().bind(AxisBinding1D::new(
            AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
            AxisOptions1D::default().sensitivity(2.0),
        ));
    });
    clamped.handle(&event, &raw);
    clamped.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert_eq!(clamped.steering(), 1.0);
}

#[test]
fn axis_bindings_resolve_highest_abs_value_and_keep_declaration_order_ties() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering()
            .bind(AxisSource1D::stick_axis(GamepadStick::Left, Axis::X))
            .bind(AxisSource1D::stick_axis(GamepadStick::Right, Axis::X));
    });

    for (axis, value) in [(GamepadAxisKind::LeftStickX, 0.4), (GamepadAxisKind::RightStickX, -0.8)] {
        let event = InputEvent {
            kind: InputEventKind::GamepadAxis { gamepad, axis, value },
            timestamp: Duration::from_millis(1),
        };
        raw.handle(&event);
        map.handle(&event, &raw);
    }
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.steering(), -0.8);

    let mut tied = InputMap::<Action>::new(|m| {
        m.steering()
            .bind(AxisSource1D::stick_axis(GamepadStick::Left, Axis::X))
            .bind(AxisSource1D::stick_axis(GamepadStick::Right, Axis::X));
    });
    for (axis, value) in [(GamepadAxisKind::LeftStickX, 0.5), (GamepadAxisKind::RightStickX, -0.5)] {
        let event = InputEvent {
            kind: InputEventKind::GamepadAxis { gamepad, axis, value },
            timestamp: Duration::from_millis(3),
        };
        raw.handle(&event);
        tied.handle(&event, &raw);
    }
    tied.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert_eq!(tied.steering(), 0.5);
}

#[test]
fn axis_actions_with_no_bindings_resolve_to_zero() {
    let mut map = InputMap::<Action>::new(|_| {});

    map.tick(Duration::from_millis(1), Duration::from_millis(1));

    assert_eq!(map.steering(), 0.0);
}

#[test]
fn axis_changed_events_use_tick_timestamps_and_level_delta_threshold() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering().bind(AxisBinding1D::new(
            AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
            AxisOptions1D::default().threshold(0.25),
        ));
    });

    let first = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: 0.5,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&first);
    map.handle(&first, &raw);
    map.tick(Duration::from_millis(10), Duration::from_millis(1));
    assert!(
        matches!(map.events().next(), Some(ActionEvent::Steering { phase: Phase::Changed, value, timestamp }) if *value == 0.5 && *timestamp == Duration::from_millis(10))
    );

    let small = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: 0.6,
        },
        timestamp: Duration::from_millis(11),
    };
    raw.handle(&small);
    map.handle(&small, &raw);
    map.tick(Duration::from_millis(20), Duration::from_millis(1));
    assert_eq!(map.steering(), 0.6);
    assert!(map.events().next().is_none());
}

#[test]
fn positive_half_rectifies_signed_axis_to_trigger_source() {
    let gamepad = GamepadId(1);
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.throttle().bind(TriggerSource::positive_half(AxisSource1D::stick_axis(
            GamepadStick::Left,
            Axis::X,
        )));
    });

    let negative = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: -0.7,
        },
        timestamp: Duration::from_millis(1),
    };
    raw.handle(&negative);
    map.handle(&negative, &raw);
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.0);

    let positive = InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: 0.7,
        },
        timestamp: Duration::from_millis(3),
    };
    raw.handle(&positive);
    map.handle(&positive, &raw);
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert_eq!(map.throttle(), 0.7);
}
