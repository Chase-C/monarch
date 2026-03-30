use monarch_input::*;
use std::time::Duration;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Jump,
    #[signal(bool)]
    Fire,
}

const OVERLAY: ContextId = ContextId::new("overlay");
const GAMEPLAY: ContextId = ContextId::new("gameplay");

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

#[test]
fn consuming_chord_suppresses_bare_trigger() {
    let mut input = InputMap::<Act>::new(|bind| {
        // OVERLAY: Shift+Space → Jump (consuming)
        bind.context(OVERLAY, |ctx| {
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::Space))
                    .and(Source::Key(KeyCode::ShiftLeft))
                    .consumes(),
            );
        });
        // GAMEPLAY: Space → Fire
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Space));
        });
    });
    // OVERLAY is higher priority (first in list)
    input.set_active(&[OVERLAY, GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    // Hold Shift+Space
    input.handle(key_press(KeyCode::ShiftLeft));
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
    assert!(!input.storage().fire); // consumed by OVERLAY
}

#[test]
fn non_consuming_fires_in_both_contexts() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(OVERLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[OVERLAY, GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
    assert!(input.storage().fire);
}

#[test]
fn intra_context_consumption() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            // Jump consumes Space (declared first → higher specificity tie = first)
            ctx.action(Act::Jump)
                .bind(Binding::new(Source::Key(KeyCode::Space)).consumes());
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Space));
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
    assert!(!input.storage().fire); // consumed by Jump
}

#[test]
fn specificity_ordering() {
    // Shift+Space (specificity 1) should evaluate before bare Space (specificity 0)
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::Space))
                    .and(Source::Key(KeyCode::ShiftLeft))
                    .consumes(),
            );
            ctx.action(Act::Fire)
                .bind(Binding::new(Source::Key(KeyCode::Space)).consumes());
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    // Hold Shift+Space
    input.handle(key_press(KeyCode::ShiftLeft));
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    assert!(input.storage().jump);
    assert!(!input.storage().fire); // Space consumed by the more specific binding
}

#[test]
fn priority_override() {
    let mut input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            // High-specificity chord with no priority override
            ctx.action(Act::Jump).bind(
                Binding::new(Source::Key(KeyCode::Space))
                    .and(Source::Key(KeyCode::ShiftLeft))
                    .consumes(),
            );
            // Low-specificity with high priority override
            ctx.action(Act::Fire).bind(
                Binding::new(Source::Key(KeyCode::Space))
                    .priority(10)
                    .consumes(),
            );
        });
    });
    input.set_active(&[GAMEPLAY]);
    input.end_frame(Duration::ZERO);

    input.handle(key_press(KeyCode::ShiftLeft));
    input.handle(key_press(KeyCode::Space));
    input.end_frame(Duration::from_millis(100));

    // Fire has priority(10), evaluates first and consumes Space
    assert!(!input.storage().jump);
    assert!(input.storage().fire);
}
