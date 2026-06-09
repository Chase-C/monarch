use monarch_input::{Axis, ButtonInput, DeltaSource1D, Preconditions};

fn main() {
    let _ = Preconditions::all([ButtonInput::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0)]);
}
