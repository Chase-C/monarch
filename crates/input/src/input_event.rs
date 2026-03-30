use std::time::Duration;

use crate::gamepad::{GamepadAxisKind, GamepadButton, GamepadId};
use crate::key_code::KeyCode;
use crate::mouse::MouseButton;

/// A platform-agnostic input event with a timestamp.
///
/// Timestamps are `Duration` since application start (or another fixed
/// epoch chosen by the event loop owner). Every event carries a timestamp.
#[derive(Debug, Clone)]
pub struct InputEvent {
    pub kind: InputEventKind,
    pub timestamp: Duration,
}

/// The payload of an input event.
#[derive(Debug, Clone)]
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
        dx: f64,
        dy: f64,
    },
    Scroll {
        dx: f64,
        dy: f64,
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
    /// Synthetic per-frame tick, used internally by `InputMap::end_frame()`
    /// to drive time-based state machine transitions (hold timers, timeouts,
    /// state-driven sources, pulse expiry). Not produced by input sources.
    Tick,
}
