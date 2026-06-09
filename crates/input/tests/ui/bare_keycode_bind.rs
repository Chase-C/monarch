use monarch_input::{AxisSource1D, InputActions, InputMap, KeyCode};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[discrete]
    Jump,
    #[axis(level)]
    Walk,
}

fn main() {
    let _ = InputMap::<Action>::new(|m| {
        m.jump().bind(KeyCode::Space);
        m.walk().bind(AxisSource1D::axis(KeyCode::D, KeyCode::A));
    });
}
