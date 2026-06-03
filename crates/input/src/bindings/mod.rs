mod axis;
mod axis1d;
mod axis2d;
mod button;
mod curve;
mod delta;
mod trigger;

pub use axis::Axis;
pub(crate) use axis::magnitude;
pub use axis1d::{AxisBinding1D, AxisOptions1D, AxisSource1D};
pub use axis2d::{AxisBinding2D, AxisClamp2D, AxisOptions2D, AxisSource2D, DeadZone2D};
pub use button::ButtonSource::{Gamepad, Key, Mouse};
pub use button::{ButtonBinding, ButtonPattern, ButtonSource};
pub use curve::AxisCurve;
pub(crate) use delta::DeltaFrame;
pub use delta::{DeltaBinding1D, DeltaBinding2D, DeltaOptions1D, DeltaOptions2D, DeltaSource1D, DeltaSource2D};
pub use trigger::{TriggerBinding, TriggerOptions, TriggerSource};
