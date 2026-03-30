use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Jump,
    #[signal(bool)]
    Fire,
    #[signal(f32)]
    Throttle,
    #[signal([f32; 2], rename = "movement")]
    Move,
}

const GAMEPLAY: ContextId = ContextId::new("gameplay");
const MENU: ContextId = ContextId::new("menu");
const EPSILON: f32 = 1e-4;

fn key_press(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: Duration::from_millis(ts),
    }
}

fn key_release(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: false,
        },
        timestamp: Duration::from_millis(ts),
    }
}

fn gamepad_axis(axis: GamepadAxisKind, value: f32, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::GamepadAxis {
            gamepad: 0,
            axis,
            value,
        },
        timestamp: Duration::from_millis(ts),
    }
}

#[test]
fn full_end_to_end() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
            ctx.action(Act::Fire)
                .bind(Source::MouseButton(MouseButton::Left));
            ctx.action(Act::Throttle)
                .bind(Source::GamepadAxis(GamepadAxisKind::LeftTrigger));
            ctx.action(Act::Move)
                .bind(Binding::new(Source::wasd()).normalize());
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    // Frame 1: press Space + feed gamepad trigger + WASD W
    input.handle(key_press(KeyCode::Space, 10));
    input.handle(gamepad_axis(GamepadAxisKind::LeftTrigger, 0.5, 10));
    input.handle(key_press(KeyCode::KeyW, 10));
    input.end_frame(Duration::from_millis(16));

    assert!(input.storage().jump);
    assert!(!input.storage().fire);
    assert!((input.storage().throttle - 0.5).abs() < EPSILON);
    let mov = input.storage().movement;
    assert!((mov[1] - 1.0).abs() < EPSILON); // W = +Y

    // Events should have been emitted for the transitions
    assert!(!input.events().is_empty());

    // Frame 2: release Space
    input.handle(key_release(KeyCode::Space, 30));
    input.end_frame(Duration::from_millis(33));

    assert!(!input.storage().jump);
}

#[test]
fn context_switch_and_rebind() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
        bind.context(MENU, |ctx| {
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Enter));
        });
    });

    // Start in GAMEPLAY
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::Space, 10));
    input.end_frame(Duration::from_millis(16));
    assert!(input.storage().jump);

    // Switch to MENU — apply context switch before feeding new events
    input.set_active(&[MENU]);
    input.end_frame(Duration::from_millis(20));

    input.handle(key_release(KeyCode::Space, 30));
    input.handle(key_press(KeyCode::Enter, 30));
    input.end_frame(Duration::from_millis(33));

    assert!(!input.storage().jump); // no Jump binding in MENU
    assert!(input.storage().fire);

    // Runtime rebind: add Space → Fire in MENU
    input.bind(MENU, Act::Fire, Source::Key(KeyCode::Space));
    input.handle(key_press(KeyCode::Space, 50));
    input.end_frame(Duration::from_millis(50));

    assert!(input.storage().fire);
}

#[test]
fn multiple_signal_types_one_frame() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
            ctx.action(Act::Throttle)
                .bind(Source::GamepadAxis(GamepadAxisKind::LeftTrigger));
            ctx.action(Act::Move)
                .bind(Source::GamepadStick(GamepadStick::Left));
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    // Feed all three in one frame
    input.handle(key_press(KeyCode::Space, 10));
    input.handle(gamepad_axis(GamepadAxisKind::LeftTrigger, 0.6, 10));
    input.handle(gamepad_axis(GamepadAxisKind::LeftStickX, 0.4, 10));
    input.handle(gamepad_axis(GamepadAxisKind::LeftStickY, -0.3, 10));
    input.end_frame(Duration::from_millis(16));

    assert!(input.storage().jump);
    assert!((input.storage().throttle - 0.6).abs() < EPSILON);
    let mov = input.storage().movement;
    assert!((mov[0] - 0.4).abs() < EPSILON);
    assert!((mov[1] - (-0.3)).abs() < EPSILON);
}
