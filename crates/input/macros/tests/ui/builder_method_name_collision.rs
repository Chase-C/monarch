use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[trigger]
    Trigger,
}

fn main() {}
