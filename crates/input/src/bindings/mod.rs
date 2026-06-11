#[macro_use]
mod macros;

mod axis;
mod axis1d;
mod axis2d;
mod button;
mod curve;
mod delta;
mod options;
mod runtime;
mod runtime_state;
mod trigger;

pub use axis::Axis;
pub(crate) use axis::SignalValue;
pub(crate) use axis1d::AxisBindingRuntime1D;
pub use axis1d::{AxisBinding1D, AxisInput1D, AxisOptions1D, AxisSource1D, stick_axis};
pub(crate) use axis2d::AxisBindingRuntime2D;
pub use axis2d::{
    AxisBinding2D, AxisClamp2D, AxisInput2D, AxisOptions2D, AxisSource2D, DeadZone2D, arrows, stick, wasd,
};
pub(crate) use button::ButtonBindingRuntime;
pub use button::{
    ButtonBinding, ButtonInput, ButtonPattern, ButtonSource, Hysteresis, PerStepSource, StepSource,
    SustainedButtonInput, ThresholdSource, gamepad_button, key, mouse_button,
};
pub use curve::AxisCurve;
pub use delta::{DeltaBinding1D, DeltaBinding2D, DeltaOptions1D, DeltaOptions2D, DeltaSource1D, DeltaSource2D};
pub(crate) use delta::{DeltaBindingRuntime1D, DeltaBindingRuntime2D, DeltaFrame};
pub use options::{BindingOptions, ButtonBindingOptions, Preconditions};
pub(crate) use runtime::{BindingRuntimeInfo, SampleBinding};
pub(crate) use runtime_state::RuntimeState;
pub(crate) use trigger::TriggerBindingRuntime;
pub use trigger::{TriggerBinding, TriggerInput, TriggerOptions, TriggerSource, trigger};
