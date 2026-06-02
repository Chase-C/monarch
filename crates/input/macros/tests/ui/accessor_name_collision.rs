use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Jump,
    #[discrete]
    JumpPressed,
}

fn main() {}
