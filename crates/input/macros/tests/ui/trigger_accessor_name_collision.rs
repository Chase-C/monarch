use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Fire,
    #[trigger]
    FirePressed,
}

fn main() {}
