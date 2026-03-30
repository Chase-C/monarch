use crate::input_event::InputEvent;

/// Bridges platform-specific event types into monarch-input's
/// platform-agnostic `InputEvent` type.
///
/// Concrete implementations are provided behind feature flags
/// (e.g., `WinitInputSource` behind the `"winit"` feature).
/// Users with custom integrations can implement this trait themselves,
/// or bypass it entirely by constructing `InputEvent` values directly.
pub trait InputSource {
    /// The platform's native event type.
    type Event;

    /// Translate a platform event into an `InputEvent`.
    /// Returns `None` if the event isn't input-related.
    fn translate(&self, event: &Self::Event) -> Option<InputEvent>;
}
