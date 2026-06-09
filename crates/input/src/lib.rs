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
    Axis, AxisBinding1D, AxisBinding2D, AxisClamp2D, AxisCurve, AxisInput1D, AxisInput2D, AxisOptions1D, AxisOptions2D,
    AxisSource1D, AxisSource2D, BindingOptions, ButtonBinding, ButtonBindingOptions, ButtonInput, ButtonPattern,
    ButtonSource, DeadZone2D, DeltaBinding1D, DeltaBinding2D, DeltaOptions1D, DeltaOptions2D, DeltaSource1D,
    DeltaSource2D, Hysteresis, PerStepSource, Preconditions, StepSource, SustainedButtonInput, ThresholdSource,
    TriggerBinding, TriggerInput, TriggerOptions, TriggerSource, arrows, gamepad_button, key, mouse_button, stick,
    stick_axis, trigger, wasd,
};
pub use event::{InputEvent, InputEventKind, InputSource};
pub use map::{
    Axis1DActionBuilder, Axis2DActionBuilder, ButtonActionBuilder, Delta1DActionBuilder, Delta2DActionBuilder,
    InputMap, MapBuilder, TriggerActionBuilder,
};
pub use physical::{GamepadAxisKind, GamepadButton, GamepadId, GamepadStick, GamepadTrigger, KeyCode, MouseButton};
pub use state::InputState;
