use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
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

#[test]
fn wasd_diagonal_magnitude() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(Source::wasd());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::KeyW));
    input.handle(key_press(KeyCode::KeyD));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    assert!(approx_eq(mov[0], 1.0)); // D = +X
    assert!(approx_eq(mov[1], 1.0)); // W = +Y
    let mag = (mov[0] * mov[0] + mov[1] * mov[1]).sqrt();
    assert!(mag > 1.4); // ~1.414
}

#[test]
fn wasd_normalized() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move)
                .bind(Binding::new(Source::wasd()).normalize());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::KeyW));
    input.handle(key_press(KeyCode::KeyD));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    let mag = (mov[0] * mov[0] + mov[1] * mov[1]).sqrt();
    assert!(mag <= 1.0 + EPSILON);
}

#[test]
fn wasd_cancellation() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(Source::wasd());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    // W (+Y) and S (-Y) cancel
    input.handle(key_press(KeyCode::KeyW));
    input.handle(key_press(KeyCode::KeyS));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    assert!(approx_eq(mov[0], 0.0));
    assert!(approx_eq(mov[1], 0.0));
}

#[test]
fn wasd_single_key_w() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(Source::wasd());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::KeyW));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    assert!(approx_eq(mov[0], 0.0));
    assert!(approx_eq(mov[1], 1.0));
}

#[test]
fn wasd_single_key_a() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(Source::wasd());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::KeyA));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    assert!(approx_eq(mov[0], -1.0));
    assert!(approx_eq(mov[1], 0.0));
}

#[test]
fn arrows_diagonal() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Move).bind(Source::arrows());
        });
    });
    input.set_active(&[GP]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::ArrowUp));
    input.handle(key_press(KeyCode::ArrowRight));
    input.end_frame(Duration::from_millis(100));

    let mov = input.storage().movement;
    assert!(approx_eq(mov[0], 1.0));
    assert!(approx_eq(mov[1], 1.0));
}
