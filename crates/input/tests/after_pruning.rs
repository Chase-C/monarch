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
fn sequence_works_after_many_expired_attempts() {
    // Repeatedly trigger the condition (A) without completing the sequence (B),
    // letting each attempt's window expire. Then finally complete the sequence.
    // Without pruning, after_completions would accumulate stale entries.
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Combo).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(100)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // 50 failed attempts: press A, let window expire, repeat
    for i in 0..50 {
        let base = (i * 200) as u64;
        input.handle(key_press(KeyCode::KeyA, base + 10));
        input.end_frame(ms(base + 10));
        input.handle(key_release(KeyCode::KeyA, base + 20));
        input.end_frame(ms(base + 20));
        // Wait past window
        input.end_frame(ms(base + 150));
    }

    // Now do a successful sequence
    let base = 10_000u64;
    input.handle(key_press(KeyCode::KeyA, base));
    input.end_frame(ms(base));
    input.handle(key_release(KeyCode::KeyA, base + 10));
    input.end_frame(ms(base + 10));
    input.handle(key_press(KeyCode::KeyB, base + 50));
    input.end_frame(ms(base + 50));

    assert!(input.storage().combo, "sequence should still work after many expired attempts");
}

#[test]
fn expired_condition_does_not_fire_after_pruning() {
    // Verify that after pruning, an old condition doesn't accidentally match.
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GP, |ctx| {
            ctx.action(Act::Combo).bind(
                Binding::new(Source::Key(KeyCode::KeyB))
                    .after(Source::Key(KeyCode::KeyA), ms(100)),
            );
        });
    });
    input.set_active(&[GP]);
    input.end_frame(ms(0));

    // Press A at t=100
    input.handle(key_press(KeyCode::KeyA, 100));
    input.end_frame(ms(100));
    input.handle(key_release(KeyCode::KeyA, 110));
    input.end_frame(ms(110));

    // Wait well past the window (many frames to trigger pruning)
    for i in 0..10 {
        input.end_frame(ms(500 + i * 100));
    }

    // Press B — should NOT fire (condition expired long ago and was pruned)
    input.handle(key_press(KeyCode::KeyB, 2000));
    input.end_frame(ms(2000));

    assert!(!input.storage().combo, "expired condition should not fire after pruning");
}
