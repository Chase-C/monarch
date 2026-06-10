use monarch_input::{DeltaSource2D, InputActions, InputMap, wasd};

#[derive(Copy, Clone, InputActions)]
enum Action {
    #[vector(level)]
    Walk,
    #[vector(delta)]
    Look,
}

fn main() {
    let _ = InputMap::<Action>::new(|m| {
        m.walk().bind(DeltaSource2D::MouseDelta);
        m.look().bind(wasd());
    });
}
