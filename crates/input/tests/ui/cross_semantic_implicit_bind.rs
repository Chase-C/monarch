use monarch_input::{AxisSource2D, DeltaSource2D, InputActions, InputMap};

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
        m.look().bind(AxisSource2D::wasd());
    });
}
