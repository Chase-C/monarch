use smallvec::SmallVec;

use crate::gamepad::{GamepadAxisKind, GamepadButton, GamepadStick};
use crate::key_code::KeyCode;
use crate::mouse::MouseButton;

/// Identifies a physical input source in monarch-input's platform-agnostic vocabulary.
///
/// `Source` implements `Into<Binding>`, so a bare source can be passed anywhere
/// a `Binding` is expected.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// A keyboard key.
    Key(KeyCode),
    /// A mouse button.
    MouseButton(MouseButton),
    /// Mouse motion (2D delta). Raw accumulated displacement per frame.
    MouseDelta,
    /// A single axis of mouse motion.
    MouseAxis(Axis),
    /// Scroll wheel (2D delta).
    Scroll,
    /// A single axis of scroll.
    ScrollAxis(Axis),
    /// A gamepad button.
    GamepadButton(GamepadButton),
    /// A single gamepad axis (trigger, one stick axis).
    GamepadAxis(GamepadAxisKind),
    /// Both axes of a gamepad stick (2D).
    GamepadStick(GamepadStick),
    /// Multiple keys composed into a 2D signal.
    CompositeKeys(CompositeKeysMap),
}

/// Selects one axis of a 2D source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
}

/// Maps keys to axis contributions for composite 2D input.
///
/// `SmallVec` avoids heap allocation for the common case (WASD = 4 entries).
#[derive(Debug, Clone, PartialEq)]
pub struct CompositeKeysMap {
    pub mappings: SmallVec<[(KeyCode, Axis, f32); 4]>,
}

impl Source {
    /// W(+Y), S(-Y), A(-X), D(+X) — standard WASD movement.
    pub fn wasd() -> Self {
        Source::CompositeKeys(CompositeKeysMap {
            mappings: SmallVec::from_slice(&[
                (KeyCode::KeyW, Axis::Y, 1.0),
                (KeyCode::KeyS, Axis::Y, -1.0),
                (KeyCode::KeyA, Axis::X, -1.0),
                (KeyCode::KeyD, Axis::X, 1.0),
            ]),
        })
    }

    /// Up(+Y), Down(-Y), Left(-X), Right(+X) — arrow key movement.
    pub fn arrows() -> Self {
        Source::CompositeKeys(CompositeKeysMap {
            mappings: SmallVec::from_slice(&[
                (KeyCode::ArrowUp, Axis::Y, 1.0),
                (KeyCode::ArrowDown, Axis::Y, -1.0),
                (KeyCode::ArrowLeft, Axis::X, -1.0),
                (KeyCode::ArrowRight, Axis::X, 1.0),
            ]),
        })
    }
}
