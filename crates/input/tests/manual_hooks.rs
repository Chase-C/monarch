use std::time::Duration;

use monarch_input::{
    ActionEvent, ActionKind, ActionStorage, InputActions, InputEvent, InputEventKind, InputMap, InputState, KeyCode,
    Phase, key,
};

#[derive(Copy, Clone)]
enum Action {
    Jump,
}

#[derive(Default)]
struct Storage {
    current: bool,
    pressed: bool,
    released: bool,
}

#[derive(Debug, PartialEq)]
enum Event {
    Jump { phase: Phase, timestamp: Duration },
}

impl ActionStorage<Action> for Storage {
    fn set_discrete(
        &mut self,
        action: Action,
        current: bool,
        pressed: bool,
        released: bool,
    ) {
        match action {
            Action::Jump => {
                self.current = current;
                self.pressed = pressed;
                self.released = released;
            },
        }
    }
}

impl ActionEvent<Action> for Event {
    fn discrete(
        action: Action,
        phase: Phase,
        timestamp: Duration,
    ) -> Self {
        match action {
            Action::Jump => Self::Jump { phase, timestamp },
        }
    }
}

impl InputActions for Action {
    type Storage = Storage;
    type Event = Event;

    fn kind(self) -> ActionKind {
        match self {
            Self::Jump => ActionKind::Discrete,
        }
    }

    fn variants() -> &'static [Self] {
        &[Self::Jump]
    }
}

#[test]
fn manual_input_actions_impl_can_drive_input_map() {
    let mut raw = InputState::new();
    let mut map = InputMap::<Action>::new(|m| {
        m.button(Action::Jump).bind(key(KeyCode::Space));
    });

    let press = InputEvent {
        kind: InputEventKind::Key {
            code: KeyCode::Space,
            pressed: true,
        },
        timestamp: Duration::from_millis(7),
    };
    raw.handle(&press);
    map.handle(&press, &raw);
    map.tick(Duration::from_millis(8), Duration::from_millis(1));

    assert!(map.storage().current);
    assert!(map.storage().pressed);
    assert!(!map.storage().released);
    assert_eq!(
        map.events().next(),
        Some(&Event::Jump {
            phase: Phase::Activated,
            timestamp: Duration::from_millis(7),
        })
    );
}
