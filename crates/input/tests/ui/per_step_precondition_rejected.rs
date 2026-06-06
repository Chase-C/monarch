use monarch_input::{Axis, ButtonSource, DeltaSource1D, Preconditions};

fn main() {
    let _ = Preconditions::all([ButtonSource::per_step(DeltaSource1D::ScrollAxis(Axis::Y), 1.0)]);
}
