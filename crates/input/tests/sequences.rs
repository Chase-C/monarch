use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    DiveAttack,
    #[signal(bool)]
    Combo,
}

const GP: ContextId = ContextId::new("gp");

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn key_press(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: true,
        },
        timestamp: ms(ts),
    }
}

fn key_release(code: KeyCode, ts: u64) -> InputEvent {
    InputEvent {
        kind: InputEventKind::Key {
            code,
            pressed: false,
        },
        timestamp: ms(ts),
    }
}

#[test]
fn after_condition_fires_within_window() {
    // Press A, then press B within 500ms → DiveAttack fires
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::DiveAttack).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press A
    input.handle(key_press(KeyCode::KeyA, 100));
    input.end_frame(ms(100));
    assert!(!input.storage().dive_attack);

    // Release A
    input.handle(key_release(KeyCode::KeyA, 150));
    input.end_frame(ms(150));

    // Press B within window
    input.handle(key_press(KeyCode::KeyB, 300));
    input.end_frame(ms(300));

    assert!(input.storage().dive_attack);
}

#[test]
fn after_condition_expired_window() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::DiveAttack).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press A
    input.handle(key_press(KeyCode::KeyA, 100));
    input.end_frame(ms(100));

    // Release A
    input.handle(key_release(KeyCode::KeyA, 150));
    input.end_frame(ms(150));

    // Press B too late (after window)
    input.handle(key_press(KeyCode::KeyB, 700));
    input.end_frame(ms(700));

    assert!(!input.storage().dive_attack);
}

#[test]
fn lenient_unrelated_input_does_not_break_sequence() {
    // Lenient (default): A, then C (unrelated), then B → still fires
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::DiveAttack).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // A
    input.handle(key_press(KeyCode::KeyA, 100));
    input.end_frame(ms(100));

    // C (unrelated)
    input.handle(key_press(KeyCode::KeyC, 200));
    input.end_frame(ms(200));

    // B (within window)
    input.handle(key_press(KeyCode::KeyB, 300));
    input.end_frame(ms(300));

    assert!(input.storage().dive_attack);
}

#[test]
fn no_condition_pressed_does_not_fire() {
    // Press B without pressing A first → does NOT fire
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::DiveAttack).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    input.handle(key_press(KeyCode::KeyB, 100));
    input.end_frame(ms(100));

    assert!(!input.storage().dive_attack);
}
