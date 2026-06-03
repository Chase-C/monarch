use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[vector(level)]
    Axis2d,
}

fn main() {}
