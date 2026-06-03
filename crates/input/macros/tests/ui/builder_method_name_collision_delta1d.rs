use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[axis(delta)]
    Delta1d,
}

fn main() {}
