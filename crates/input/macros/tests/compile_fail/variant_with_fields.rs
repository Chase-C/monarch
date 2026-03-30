use monarch_input::InputActions;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    #[signal(bool)]
    Jump(u32),
}

fn main() {}
