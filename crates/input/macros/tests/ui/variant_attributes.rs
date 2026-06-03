use monarch_input::{InputActions, InputMap};

#[derive(Copy, Clone, InputActions)]
enum Action {
    /// Opens the menu.
    #[allow(deprecated)]
    #[discrete]
    OpenMenu,
}

fn main() {
    let map = InputMap::<Action>::new(|m| {
        m.open_menu();
    });
    let _ = map.open_menu();
}
