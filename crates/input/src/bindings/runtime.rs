use crate::state::InputState;

/// Arbitration metadata the map runtime reads from every competing binding.
pub(crate) trait BindingRuntimeInfo {
    fn priority(&self) -> i32;
    fn threshold(&self) -> f32;
    fn is_differentiated(&self) -> bool {
        false
    }
}

/// Per-frame sampling for bindings that read continuous input state.
pub(crate) trait SampleBinding {
    fn sample(
        &mut self,
        state: &InputState,
    );
}
