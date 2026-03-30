use monarch_input::*;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    #[signal(bool)]
    Jump,
    #[signal(bool)]
    Fire,
    #[signal([f32; 2], rename = "movement")]
    Move,
}

const GAMEPLAY: ContextId = ContextId::new("gameplay");
const MENU: ContextId = ContextId::new("menu");

#[test]
fn same_source_detected() {
    let input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Space));
        });
    });

    let conflicts = input.conflicts(GAMEPLAY);
    assert_eq!(conflicts.len(), 1);
}

#[test]
fn no_overlap_empty() {
    let input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Enter));
        });
    });

    let conflicts = input.conflicts(GAMEPLAY);
    assert!(conflicts.is_empty());
}

#[test]
fn composite_overlap_with_key() {
    let input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Move).bind(Source::wasd());
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::KeyW));
        });
    });

    let conflicts = input.conflicts(GAMEPLAY);
    assert!(!conflicts.is_empty());
}

#[test]
fn different_contexts_independent() {
    let input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Jump).bind(Source::Key(KeyCode::Space));
        });
        bind.context(MENU, |ctx| {
            ctx.action(Act::Fire).bind(Source::Key(KeyCode::Space));
        });
    });

    // Each context checked independently — no cross-context conflicts
    assert!(input.conflicts(GAMEPLAY).is_empty());
    assert!(input.conflicts(MENU).is_empty());
}

#[test]
fn gamepad_stick_overlaps_with_constituent_axis() {
    let input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Move)
                .bind(Source::GamepadStick(GamepadStick::Left));
            ctx.action(Act::Jump)
                .bind(Source::GamepadAxis(GamepadAxisKind::LeftStickX));
        });
    });

    let conflicts = input.conflicts(GAMEPLAY);
    assert!(!conflicts.is_empty(), "GamepadStick(Left) should overlap with GamepadAxis(LeftStickX)");
}

#[test]
fn gamepad_stick_does_not_overlap_with_unrelated_axis() {
    let input = InputMap::<Act>::new(|bind| {
        bind.context(GAMEPLAY, |ctx| {
            ctx.action(Act::Move)
                .bind(Source::GamepadStick(GamepadStick::Left));
            ctx.action(Act::Jump)
                .bind(Source::GamepadAxis(GamepadAxisKind::RightStickX));
        });
    });

    let conflicts = input.conflicts(GAMEPLAY);
    assert!(conflicts.is_empty(), "GamepadStick(Left) should not overlap with RightStickX");
}
