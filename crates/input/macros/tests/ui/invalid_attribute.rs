use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[trigger(level)]
    Fire,
}

fn main() {}
