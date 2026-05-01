use monarch_input::{InputActions, InputMap};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    OpenMenu,
}

fn main() {
    let map = InputMap::<Action>::new(|m| {
        m.open_menu();
    });
    let _ = map.open_menu();
    let _ = map.open_menu_pressed();
    let _ = map.open_menu_released();
}
