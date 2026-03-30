use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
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
fn strict_rejects_unrelated_input_between_steps() {
    // Strict: A, then C (unrelated), then B → should NOT fire
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Combo).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500))
                    .strict(),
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

    // Press C (unrelated) — should invalidate the strict sequence
    input.handle(key_press(KeyCode::KeyC, 200));
    input.end_frame(ms(200));

    // Press B within window — should NOT fire due to strict
    input.handle(key_press(KeyCode::KeyB, 300));
    input.end_frame(ms(300));

    assert!(!input.storage().combo);
}

#[test]
fn strict_allows_clean_sequence() {
    // Strict: A, then B with no unrelated input → should fire
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Combo).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500))
                    .strict(),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press A
    input.handle(key_press(KeyCode::KeyA, 100));
    input.end_frame(ms(100));

    // Release A (release of the condition key is allowed)
    input.handle(key_release(KeyCode::KeyA, 150));
    input.end_frame(ms(150));

    // Press B within window — should fire
    input.handle(key_press(KeyCode::KeyB, 200));
    input.end_frame(ms(200));

    assert!(input.storage().combo);
}

#[test]
fn lenient_allows_unrelated_input_between_steps() {
    // Lenient (default): A, C (unrelated), B → should fire
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Combo).bind(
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

    // Press C (unrelated)
    input.handle(key_press(KeyCode::KeyC, 200));
    input.end_frame(ms(200));

    // Press B within window — should fire (lenient)
    input.handle(key_press(KeyCode::KeyB, 300));
    input.end_frame(ms(300));

    assert!(input.storage().combo);
}

#[test]
fn strict_same_frame_unrelated_input_rejects() {
    // Strict: A pressed in earlier frame, then C and B both in same frame
    // The unrelated C should still invalidate even within the same frame.
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Combo).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(500))
                    .strict(),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press A
    input.handle(key_press(KeyCode::KeyA, 100));
    input.end_frame(ms(100));

    // Release A, press C, press B all in same frame
    input.handle(key_release(KeyCode::KeyA, 200));
    input.handle(key_press(KeyCode::KeyC, 210));
    input.handle(key_press(KeyCode::KeyB, 220));
    input.end_frame(ms(220));

    assert!(!input.storage().combo);
}
