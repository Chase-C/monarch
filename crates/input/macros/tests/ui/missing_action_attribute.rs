use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Jump,
    Fire,
}

fn main() {}
