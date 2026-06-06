use std::time::Duration;

use monarch_input::{
    Axis, AxisBinding1D, AxisOptions1D, AxisSource1D, BindingOptions, ButtonBinding, ButtonBindingOptions,
    ButtonPattern, ButtonSource, DeltaBinding2D, DeltaOptions2D, DeltaSource1D, DeltaSource2D, GamepadAxisKind,
    GamepadId, GamepadStick, InputActions, InputEvent, InputEventKind, InputMap, InputState, Key, KeyCode, Mouse,
    MouseButton, Phase, Preconditions,
};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Save,
    #[vector(delta)]
    Look,
    #[discrete]
    LowPriority,
    #[discrete]
    HighPriority,
    #[axis(level)]
    Steering,
}

fn key(
    code: KeyCode,
    pressed: bool,
    timestamp: u64,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key { code, pressed },
        timestamp: Duration::from_millis(timestamp),
    }
}

fn mouse_button(
    button: MouseButton,
    pressed: bool,
    timestamp: u64,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::MouseButton { button, pressed },
        timestamp: Duration::from_millis(timestamp),
    }
}

fn motion(
    dx: f32,
    dy: f32,
    timestamp: u64,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::MouseMotion { dx, dy },
        timestamp: Duration::from_millis(timestamp),
    }
}

fn gamepad_axis(
    axis: GamepadAxisKind,
    value: f32,
    timestamp: u64,
) -> InputEvent {
    InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad: GamepadId(1),
            axis,
            value,
        },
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

#[test]
fn option_accessors_expose_defaults_and_configured_values() {
    let empty = BindingOptions::default();
    assert_eq!(empty.priority_value(), 0);
    assert!(empty.preconditions_value().sources().is_empty());

    let preconditions = Preconditions::all([Key(KeyCode::ControlLeft)]);
    assert_eq!(preconditions.sources(), &[Key(KeyCode::ControlLeft)]);

    let options = BindingOptions::default()
        .priority(3)
        .preconditions(preconditions.clone());
    assert_eq!(options.priority_value(), 3);
    assert_eq!(options.preconditions_value().sources(), preconditions.sources());

    let button_options = ButtonBindingOptions::default()
        .priority(4)
        .preconditions(preconditions.clone());
    let binding = ButtonBinding::with_options(ButtonPattern::press(Key(KeyCode::S)), button_options);
    assert_eq!(binding.options().priority_value(), 4);
    assert_eq!(
        binding.options().preconditions_value().sources(),
        preconditions.sources()
    );

    let continuous = DeltaBinding2D::with_options(DeltaSource2D::MouseDelta, DeltaOptions2D::default(), options);
    assert_eq!(continuous.options().priority_value(), 3);
}

#[test]
fn discrete_precondition_must_be_held_when_trigger_edge_arrives() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.save().bind(ButtonBinding::with_options(
            ButtonPattern::press(Key(KeyCode::S)),
            ButtonBindingOptions::default().preconditions(Preconditions::all([Key(KeyCode::ControlLeft)])),
        ));
    });

    handle(&mut raw, &mut map, key(KeyCode::S, true, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert!(!map.save());
    assert!(!map.save_pressed());
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, key(KeyCode::ControlLeft, true, 3));
    map.tick(Duration::from_millis(4), Duration::from_millis(1));
    assert!(!map.save());
    assert!(!map.save_pressed());
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, key(KeyCode::S, false, 5));
    map.tick(Duration::from_millis(6), Duration::from_millis(1));

    handle(&mut raw, &mut map, key(KeyCode::S, true, 7));
    map.tick(Duration::from_millis(8), Duration::from_millis(1));
    assert!(map.save());
    assert!(map.save_pressed());
    assert!(matches!(
        map.events().next(),
        Some(ActionEvent::Save { phase: Phase::Activated, timestamp })
            if *timestamp == Duration::from_millis(7)
    ));
}

#[test]
fn continuous_precondition_gates_delta_binding() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.look().bind(DeltaBinding2D::with_options(
            DeltaSource2D::MouseDelta,
            DeltaOptions2D::default(),
            BindingOptions::default().preconditions(Preconditions::all([Mouse(MouseButton::Right)])),
        ));
    });

    handle(&mut raw, &mut map, motion(3.0, -1.0, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));
    assert_eq!(map.look(), [0.0, 0.0]);
    assert!(map.events().next().is_none());

    handle(&mut raw, &mut map, mouse_button(MouseButton::Right, true, 3));
    handle(&mut raw, &mut map, motion(3.0, -1.0, 4));
    map.tick(Duration::from_millis(5), Duration::from_millis(1));

    assert_eq!(map.look(), [3.0, -1.0]);
    assert!(matches!(
        map.events().next(),
        Some(ActionEvent::Look { phase: Phase::Changed, value, timestamp })
            if *value == [3.0, -1.0] && *timestamp == Duration::from_millis(5)
    ));
}

#[test]
fn multiple_preconditioned_bindings_express_or() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.save()
            .bind(ButtonBinding::with_options(
                ButtonPattern::press(Key(KeyCode::S)),
                ButtonBindingOptions::default().preconditions(Preconditions::all([Key(KeyCode::ControlLeft)])),
            ))
            .bind(ButtonBinding::with_options(
                ButtonPattern::press(Key(KeyCode::S)),
                ButtonBindingOptions::default().preconditions(Preconditions::all([Key(KeyCode::ShiftLeft)])),
            ));
    });

    handle(&mut raw, &mut map, key(KeyCode::ControlLeft, true, 1));
    handle(&mut raw, &mut map, key(KeyCode::S, true, 2));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));
    assert!(map.save_pressed());

    handle(&mut raw, &mut map, key(KeyCode::S, false, 4));
    handle(&mut raw, &mut map, key(KeyCode::ControlLeft, false, 5));
    map.tick(Duration::from_millis(6), Duration::from_millis(1));

    handle(&mut raw, &mut map, key(KeyCode::ShiftLeft, true, 7));
    handle(&mut raw, &mut map, key(KeyCode::S, true, 8));
    map.tick(Duration::from_millis(9), Duration::from_millis(1));
    assert!(map.save_pressed());
}

#[test]
fn higher_priority_button_binding_events_are_published_first() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.low_priority().bind(ButtonBinding::with_options(
            ButtonPattern::press(Key(KeyCode::Space)),
            ButtonBindingOptions::default().priority(-10),
        ));
        m.high_priority().bind(ButtonBinding::with_options(
            ButtonPattern::press(Key(KeyCode::Space)),
            ButtonBindingOptions::default().priority(10),
        ));
    });

    handle(&mut raw, &mut map, key(KeyCode::Space, true, 1));
    map.tick(Duration::from_millis(2), Duration::from_millis(1));

    let names: Vec<_> = map
        .events()
        .map(|event| match event {
            ActionEvent::LowPriority { .. } => "low",
            ActionEvent::HighPriority { .. } => "high",
            ActionEvent::Save { .. } | ActionEvent::Look { .. } | ActionEvent::Steering { .. } => "other",
        })
        .collect();
    assert_eq!(names, ["high", "low"]);
}

#[test]
fn higher_priority_continuous_binding_wins_value_ties() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.steering()
            .bind(AxisBinding1D::with_options(
                AxisSource1D::stick_axis(GamepadStick::Left, Axis::X),
                AxisOptions1D::default(),
                BindingOptions::default().priority(-1),
            ))
            .bind(AxisBinding1D::with_options(
                AxisSource1D::stick_axis(GamepadStick::Right, Axis::X),
                AxisOptions1D::default(),
                BindingOptions::default().priority(1),
            ));
    });

    handle(&mut raw, &mut map, gamepad_axis(GamepadAxisKind::LeftStickX, 0.5, 1));
    handle(&mut raw, &mut map, gamepad_axis(GamepadAxisKind::RightStickX, -0.5, 2));
    map.tick(Duration::from_millis(3), Duration::from_millis(1));

    assert_eq!(map.steering(), -0.5);
}

#[test]
fn per_step_button_sources_are_rejected_as_preconditions() {
    assert!(
        std::panic::catch_unwind(|| {
            Preconditions::all([ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0)]);
        })
        .is_err()
    );
}
