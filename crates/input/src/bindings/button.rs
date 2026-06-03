use crate::physical::{GamepadButton, KeyCode, MouseButton};
use crate::state::InputState;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ButtonSource {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
}

impl ButtonSource {
    pub(crate) fn pressed(
        self,
        state: &InputState,
    ) -> bool {
        match self {
            Self::Key(k) => state.key_held(k),
            Self::Mouse(b) => state.mouse_button_held(b),
            Self::Gamepad(b) => state.gamepad_button_held_any(b),
        }
    }
}
impl From<KeyCode> for ButtonSource {
    fn from(value: KeyCode) -> Self {
        Self::Key(value)
    }
}
impl From<MouseButton> for ButtonSource {
    fn from(value: MouseButton) -> Self {
        Self::Mouse(value)
    }
}
impl From<GamepadButton> for ButtonSource {
    fn from(value: GamepadButton) -> Self {
        Self::Gamepad(value)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ButtonPattern {
    Press(ButtonSource),
}
impl ButtonPattern {
    pub fn press(source: impl Into<ButtonSource>) -> Self {
        Self::Press(source.into())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ButtonBinding {
    pub pattern: ButtonPattern,
}
impl ButtonBinding {
    pub fn press(source: impl Into<ButtonSource>) -> Self {
        Self {
            pattern: ButtonPattern::press(source),
        }
    }
}
impl From<ButtonSource> for ButtonBinding {
    fn from(value: ButtonSource) -> Self {
        Self::press(value)
    }
}
impl From<KeyCode> for ButtonBinding {
    fn from(value: KeyCode) -> Self {
        Self::press(value)
    }
}
impl From<MouseButton> for ButtonBinding {
    fn from(value: MouseButton) -> Self {
        Self::press(value)
    }
}
impl From<GamepadButton> for ButtonBinding {
    fn from(value: GamepadButton) -> Self {
        Self::press(value)
    }
}
