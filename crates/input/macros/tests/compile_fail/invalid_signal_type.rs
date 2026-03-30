use monarch_input::InputActions;

#[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    #[signal(u32)]
    Jump,
}

fn main() {}
