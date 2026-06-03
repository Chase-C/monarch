mod axis;
mod button;
mod curve;
mod trigger;

pub(crate) use axis::magnitude;
pub use axis::{
    Axis, AxisBinding1D, AxisBinding2D, AxisClamp2D, AxisOptions1D, AxisOptions2D, AxisSource1D, AxisSource2D,
    DeadZone2D,
};
pub use button::ButtonSource::{Gamepad, Key, Mouse};
pub use button::{ButtonBinding, ButtonPattern, ButtonSource};
pub use curve::AxisCurve;
pub use trigger::{TriggerBinding, TriggerOptions, TriggerSource};
