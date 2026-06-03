mod axis;
mod button;
mod curve;
mod delta;
mod trigger;

pub(crate) use axis::magnitude;
pub use axis::{
    Axis, AxisBinding1D, AxisBinding2D, AxisClamp2D, AxisOptions1D, AxisOptions2D, AxisSource1D, AxisSource2D,
    DeadZone2D,
};
pub use button::ButtonSource::{Gamepad, Key, Mouse};
pub use button::{ButtonBinding, ButtonPattern, ButtonSource};
pub use curve::AxisCurve;
pub(crate) use delta::DeltaFrame;
pub use delta::{DeltaBinding1D, DeltaBinding2D, DeltaOptions1D, DeltaOptions2D, DeltaSource1D, DeltaSource2D};
pub use trigger::{TriggerBinding, TriggerOptions, TriggerSource};
