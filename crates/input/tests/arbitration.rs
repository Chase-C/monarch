use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Jump,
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

fn key_press(code: KeyCode) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: Duration::from_millis(100),
    }
}

fn key_release(code: KeyCode) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: false,
        },
        timestamp: Duration::from_millis(200),
    }
}

fn gamepad_axis(axis: GamepadAxisKind, value: f32) -> InputEvent {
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
fn bool_or_behavior() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Jump)
                .bind(Source::Key(KeyCode::Space))
                .bind(Source::Key(KeyCode::Enter));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    // Press only Space
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));
    assert!(input.storage().jump);

    // Release Space, press Enter
    input.handle(key_release(KeyCode::Space));
    input.handle(key_press(KeyCode::Enter));
    input.end_frame(Duration::from_millis(200));
    assert!(input.storage().jump);

    // Release both
    input.handle(key_release(KeyCode::Enter));
    input.end_frame(Duration::from_millis(300));
    assert!(!input.storage().jump);
}

#[test]
fn f32_higher_magnitude_wins() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle)
                .bind(Source::GamepadAxis(GamepadAxisKind::LeftTrigger))
                .bind(Source::GamepadAxis(GamepadAxisKind::RightTrigger));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(gamepad_axis(GamepadAxisKind::LeftTrigger, 0.3));
    input.handle(gamepad_axis(GamepadAxisKind::RightTrigger, 0.7));
    input.end_frame(Duration::from_millis(100));

    assert!(approx_eq(input.storage().throttle, 0.7));
}

#[test]
fn f32x2_higher_magnitude_wins() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move)
                .bind(Source::GamepadStick(GamepadStick::Left))
                .bind(Source::wasd());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    // Stick at [0.3, 0.3] (mag ~0.42), WASD W+D held (mag ~1.41)
    input.handle(gamepad_axis(GamepadAxisKind::LeftStickX, 0.3));
    input.handle(gamepad_axis(GamepadAxisKind::LeftStickY, 0.3));
    input.handle(key_press(KeyCode::KeyW));
    input.handle(key_press(KeyCode::KeyD));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    // WASD should win (higher magnitude)
    assert!(approx_eq(mov[0], 1.0)); // D = +X
    assert!(approx_eq(mov[1], 1.0)); // W = +Y
}

#[test]
fn release_transitions_to_default() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    // Press
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));
    assert!(input.storage().jump);

    // Release
    input.handle(key_release(KeyCode::Space));
    input.end_frame(Duration::from_millis(200));
    assert!(!input.storage().jump);

    // Verify transition event was emitted
    assert!(!input.events().is_empty());
}

#[test]
fn threshold_from_binding() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Throttle).bind(
                Binding::new(Source::GamepadAxis(GamepadAxisKind::LeftTrigger)).threshold(0.1),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    // Small change: 0.0 → 0.05 (below threshold 0.1)
    input.handle(gamepad_axis(GamepadAxisKind::LeftTrigger, 0.05));
    input.end_frame(Duration::from_millis(100));

    // Signal should still update
    // But NO event should be emitted (change magnitude 0.05 < threshold 0.1)
    assert!(input.events().is_empty());

    // Larger change: 0.05 → 0.2 (change of 0.15, above threshold)
    input.handle(gamepad_axis(GamepadAxisKind::LeftTrigger, 0.2));
    input.end_frame(Duration::from_millis(200));

    // Now event should be emitted
    assert!(!input.events().is_empty());
}
