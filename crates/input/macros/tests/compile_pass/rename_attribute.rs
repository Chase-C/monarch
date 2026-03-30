use monarch_input::InputActions;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    #[signal(bool)]
    Jump,
    #[signal([f32; 2], rename = "movement")]
    Move,
}

fn main() {
    // Verify rename: event variant is "Movement", not "Move"
    let _: ActionEvent = ActionEvent::Movement {
        value: [1.0, 0.0],
        prev: [0.0, 0.0],
        timestamp: std::time::Duration::ZERO,
        phase: monarch_input::Phase::Completed,
    };

    // Verify the accessor trait was generated with the renamed method
    fn _check_trait<T: ActionAccessors>(_t: &T) {}
}
