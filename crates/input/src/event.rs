use std::time::Duration;

use crate::physical::{GamepadAxisKind, GamepadButton, GamepadId, KeyCode, MouseButton};

#[derive(Debug, Clone, PartialEq)]
pub struct InputEvent {
    pub kind: InputEventKind,
    pub timestamp: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputEventKind {
    Key {
        code: KeyCode,
        pressed: bool,
    },
    MouseButton {
        button: MouseButton,
        pressed: bool,
    },
    MouseMotion {
        dx: f32,
        dy: f32,
    },
    Scroll {
        dx: f32,
        dy: f32,
    },
    GamepadButton {
        gamepad: GamepadId,
        button: GamepadButton,
        pressed: bool,
    },
    GamepadAxis {
        gamepad: GamepadId,
        axis: GamepadAxisKind,
        value: f32,
    },
    GamepadConnected {
        gamepad: GamepadId,
    },
    GamepadDisconnected {
        gamepad: GamepadId,
    },
}

pub trait InputSource {
    type Event;
    fn translate(
        &self,
        event: &Self::Event,
    ) -> Option<InputEvent>;
}
