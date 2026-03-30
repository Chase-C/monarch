use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(f32)]
    Throttle,
    #[signal([f32; 2], rename = "movement")]
    Move,
}

const GP: ContextId = ContextId::new("gp");

const EPSILON: f32 = 1e-4;

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < EPSILON
}

fn gamepad_axis_event(axis: GamepadAxisKind, value: f32) -> InputEvent {
    InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad: 0,
            axis,
            value,
        },
        timestamp: Duration::from_millis(100),
    }
}

#[test]
fn dead_zone_and_outer_combined() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftTrigger))
                    .dead_zone(0.1)
                    .outer_dead_zone(0.9),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftTrigger, 0.5));
    input.end_frame(Duration::from_millis(100));

    // (0.5 - 0.1) / (0.9 - 0.1) = 0.4 / 0.8 = 0.5
    assert!(approx_eq(input.storage().throttle, 0.5));
}

#[test]
fn dead_zone_below_threshold_zero() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftTrigger)).dead_zone(0.1),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftTrigger, 0.05));
    input.end_frame(Duration::from_millis(100));

    assert_eq!(input.storage().throttle, 0.0);
}

#[test]
fn outer_dead_zone_at_threshold() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftTrigger))
                    .outer_dead_zone(0.9),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftTrigger, 0.95));
    input.end_frame(Duration::from_millis(100));

    assert!(approx_eq(input.storage().throttle, 1.0));
}

#[test]
fn sensitivity_with_clamp() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftTrigger))
                    .sensitivity(2.0)
                    .clamp(-1.0, 1.0),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftTrigger, 0.8));
    input.end_frame(Duration::from_millis(100));

    // 0.8 * 2.0 = 1.6 → clamped to 1.0
    assert!(approx_eq(input.storage().throttle, 1.0));
}

#[test]
fn quadratic_curve_known_value() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftTrigger))
                    .curve(AxisCurve::Quadratic),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftTrigger, 0.5));
    input.end_frame(Duration::from_millis(100));

    assert!(approx_eq(input.storage().throttle, 0.25));
}

#[test]
fn invert_negates_value() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftStickX)).invert(),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftStickX, 0.7));
    input.end_frame(Duration::from_millis(100));

    assert!(approx_eq(input.storage().throttle, -0.7));
}

#[test]
fn radial_dead_zone_f32x2() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(
                Binding::new(Source::GamepadStick(GamepadStick::Left)).dead_zone(0.2),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    // Feed stick axis values: [0.3, 0.0]
    input.handle(gamepad_axis_event(GamepadAxisKind::LeftStickX, 0.3));
    input.handle(gamepad_axis_event(GamepadAxisKind::LeftStickY, 0.0));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    // mag=0.3, remapped=(0.3-0.2)/(1.0-0.2) = 0.1/0.8 = 0.125, direction=[1,0]
    assert!(approx_eq(mov[0], 0.125));
    assert!(approx_eq(mov[1], 0.0));
}

#[test]
fn per_axis_dead_zone_f32x2() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(
                Binding::new(Source::GamepadStick(GamepadStick::Left)).dead_zone_per_axis(0.1),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis_event(GamepadAxisKind::LeftStickX, 0.5));
    input.handle(gamepad_axis_event(GamepadAxisKind::LeftStickY, 0.05));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    // X: (0.5-0.1)/(1.0-0.1) = 0.4/0.9 ≈ 0.4444
    assert!(mov[0] > 0.4);
    // Y: 0.05 < 0.1 → 0.0
    assert_eq!(mov[1], 0.0);
}
