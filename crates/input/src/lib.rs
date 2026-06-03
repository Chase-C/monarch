extern crate self as monarch_input;

mod action;
mod bindings;
mod event;
mod map;
mod physical;
mod state;

pub use monarch_input_macros::InputActions;

pub use action::{ActionEvent, ActionKind, ActionStorage, InputActions, Phase};
pub use bindings::{
    AxisCurve, ButtonBinding, ButtonPattern, ButtonSource, Gamepad, Key, Mouse, TriggerBinding, TriggerOptions,
    TriggerSource,
};
pub use event::{InputEvent, InputEventKind, InputSource};
pub use map::{ButtonActionBuilder, InputMap, MapBuilder, TriggerActionBuilder};
pub use physical::{GamepadAxisKind, GamepadButton, GamepadId, GamepadStick, GamepadTrigger, KeyCode, MouseButton};
pub use state::InputState;
