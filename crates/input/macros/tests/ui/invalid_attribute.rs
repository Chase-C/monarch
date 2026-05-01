use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[trigger]
    Fire,
}

fn main() {}
