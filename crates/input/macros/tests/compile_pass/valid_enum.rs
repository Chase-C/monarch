use monarch_input::InputActions;
use monarch_input::InputActionsTrait;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    #[signal(bool)]
    Jump,
    #[signal(f32)]
    Throttle,
    #[signal([f32; 2])]
    Look,
}

fn main() {
    // Verify the generated types exist and are usable
    let _storage = ActionStorage::default();
    let _: ActionEvent = ActionEvent::Jump {
        value: true,
        prev: false,
        timestamp: std::time::Duration::ZERO,
        phase: monarch_input::Phase::Completed,
    };

    // Verify InputActions impl
    assert_eq!(Action::count(), 3);
    assert_eq!(Action::Jump.index(), 0);
    assert_eq!(Action::Throttle.index(), 1);
    assert_eq!(Action::Look.index(), 2);
}
