use monarch_input::InputActions;

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[vector(delta)]
    Delta2d,
}

fn main() {}
