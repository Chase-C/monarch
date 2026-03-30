/// Opaque identifier for a connected gamepad.
pub type GamepadId = u32;

/// Platform-agnostic gamepad button using the standard gamepad layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadButton {
    // Face buttons (Xbox-style naming: South=A, East=B, North=Y, West=X)
    South,
    East,
    North,
    West,

    // Shoulder
    LeftBumper,
    RightBumper,
    /// Digital click of the left trigger (full pull).
    LeftTrigger2,
    /// Digital click of the right trigger (full pull).
    RightTrigger2,

    // Center
    Select,
    Start,

    // Stick clicks
    LeftStick,
    RightStick,

    // D-Pad
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,

    /// Escape hatch for buttons not covered above.
    Other(u32),
}

/// A single gamepad axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadAxisKind {
    LeftStickX,
    LeftStickY,
    RightStickX,
    RightStickY,
    LeftTrigger,
    RightTrigger,
    /// Escape hatch for axes not covered above.
    Other(u32),
}

/// Identifies a gamepad stick (both axes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadStick {
    Left,
    Right,
}
