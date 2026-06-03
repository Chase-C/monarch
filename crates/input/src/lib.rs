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
    Axis, AxisBinding1D, AxisCurve, AxisOptions1D, AxisSource1D, ButtonBinding, ButtonPattern, ButtonSource, Gamepad,
    Key, Mouse, TriggerBinding, TriggerOptions, TriggerSource,
};
pub use event::{InputEvent, InputEventKind, InputSource};
pub use map::{Axis1DActionBuilder, ButtonActionBuilder, InputMap, MapBuilder, TriggerActionBuilder};
pub use physical::{GamepadAxisKind, GamepadButton, GamepadId, GamepadStick, GamepadTrigger, KeyCode, MouseButton};
pub use state::InputState;
