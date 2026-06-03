use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[axis(level)]
    Axis1d,
}

fn main() {}
