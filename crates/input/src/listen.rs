use crate::input_event::{InputEvent, InputEventKind};
use crate::source::Source;

/// Filter for listening mode — restricts which device types are captured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenFilter {
    /// Capture any physical input.
    Any,
    /// Only keyboard keys.
    Keyboard,
    /// Only mouse buttons and axes.
    Mouse,
    /// Only gamepad buttons and axes.
    Gamepad,
}

/// Internal state for listening mode.
pub(crate) struct ListenState {
    pub filter: ListenFilter,
    pub captured: Option<Source>,
}

impl ListenState {
    pub fn new(filter: ListenFilter) -> Self {
        Self {
            filter,
            captured: None,
        }
    }

    /// Try to capture a source from the event. Returns `true` if captured.
    pub fn try_capture(&mut self, event: &InputEvent) -> bool {
        if self.captured.is_some() {
            return false;
        }

        let source = match &event.kind {
            InputEventKind::Key { code, pressed: true } => Some(Source::Key(*code)),
            InputEventKind::MouseButton {
                button,
                pressed: true,
            } => Some(Source::MouseButton(*button)),
            InputEventKind::MouseMotion { .. } => Some(Source::MouseDelta),
            InputEventKind::GamepadButton {
                button,
                pressed: true,
                ..
            } => Some(Source::GamepadButton(*button)),
            InputEventKind::GamepadAxis { axis, value, .. } => {
                // Only capture significant axis movement
                if value.abs() > 0.5 {
                    Some(Source::GamepadAxis(*axis))
                } else {
                    None
                }
            }
            _ => None,
        };

        if let Some(source) = source {
            if self.matches_filter(&source) {
                self.captured = Some(source);
                return true;
            }
        }

        false
    }

    fn matches_filter(&self, source: &Source) -> bool {
        match self.filter {
            ListenFilter::Any => true,
            ListenFilter::Keyboard => matches!(source, Source::Key(_)),
            ListenFilter::Mouse => matches!(
                source,
                Source::MouseButton(_) | Source::MouseDelta | Source::MouseAxis(_)
            ),
            ListenFilter::Gamepad => matches!(
                source,
                Source::GamepadButton(_)
                    | Source::GamepadAxis(_)
                    | Source::GamepadStick(_)
            ),
        }
    }
}
