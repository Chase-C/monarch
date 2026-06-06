use std::ops::RangeInclusive;
use std::time::Duration;

use crate::bindings::button::ButtonSource;
use crate::bindings::curve::AxisCurve;
use crate::bindings::trigger::{TriggerSource, TriggerSourceState};
use crate::physical::{GamepadButton, GamepadStick, GamepadTrigger, KeyCode, MouseButton};
use crate::state::InputState;

use super::axis::{Axis, stick_axis_kind, validate_axis_dead_zones};
use super::delta::{DeltaBinding1D, DeltaBindingRuntime1D, DeltaFrame};
use super::{BindingOptions, BindingOptionsRuntime};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AxisOptions1D {
    dead_zone: f32,
    outer_dead_zone: f32,
    curve: AxisCurve,
    sensitivity: f32,
    invert: bool,
    clamp: Option<(f32, f32)>,
    threshold: f32,
}
impl Default for AxisOptions1D {
    fn default() -> Self {
        Self {
            dead_zone: 0.0,
            outer_dead_zone: 0.0,
            curve: AxisCurve::Linear,
            sensitivity: 1.0,
            invert: false,
            clamp: None,
            threshold: 0.01,
        }
    }
}
impl AxisOptions1D {
    pub fn dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        validate_axis_dead_zones(value, self.outer_dead_zone);
        self.dead_zone = value;
        self
    }
    pub fn outer_dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        validate_axis_dead_zones(self.dead_zone, value);
        self.outer_dead_zone = value;
        self
    }
    pub fn curve(
        mut self,
        curve: AxisCurve,
    ) -> Self {
        self.curve = curve;
        self
    }
    pub fn sensitivity(
        mut self,
        sensitivity: f32,
    ) -> Self {
        assert!(sensitivity.is_finite());
        self.sensitivity = sensitivity;
        self
    }
    pub fn invert(
        mut self,
        invert: bool,
    ) -> Self {
        self.invert = invert;
        self
    }
    pub fn clamp(
        mut self,
        range: RangeInclusive<f32>,
    ) -> Self {
        let start = *range.start();
        let end = *range.end();
        assert!(start.is_finite() && end.is_finite() && start <= end);
        self.clamp = Some((start, end));
        self
    }
    pub fn threshold(
        mut self,
        threshold: f32,
    ) -> Self {
        assert!(threshold.is_finite() && threshold >= 0.0);
        self.threshold = threshold;
        self
    }
    pub fn threshold_value(&self) -> f32 {
        self.threshold
    }
    fn process(
        &self,
        value: f32,
    ) -> f32 {
        assert!(self.dead_zone + self.outer_dead_zone < 1.0);
        let sign = value.signum();
        let mut magnitude = value.abs().clamp(0.0, 1.0);
        if magnitude <= self.dead_zone {
            magnitude = 0.0;
        } else if magnitude >= 1.0 - self.outer_dead_zone {
            magnitude = 1.0;
        } else {
            magnitude = (magnitude - self.dead_zone) / (1.0 - self.dead_zone - self.outer_dead_zone);
        }
        let mut value = self.curve.apply(sign * magnitude);
        value *= self.sensitivity;
        if self.invert {
            value = -value;
        }
        if let Some((start, end)) = self.clamp {
            value = value.clamp(start, end);
        }
        value.clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AxisSource1D {
    StickAxis { stick: GamepadStick, axis: Axis },
    Axis { pos: TriggerSource, neg: TriggerSource },
    Trigger(TriggerSource),
}
impl AxisSource1D {
    pub fn stick_axis(
        stick: GamepadStick,
        axis: Axis,
    ) -> Self {
        Self::StickAxis { stick, axis }
    }
    pub fn axis(
        pos: impl Into<TriggerSource>,
        neg: impl Into<TriggerSource>,
    ) -> Self {
        Self::Axis {
            pos: pos.into(),
            neg: neg.into(),
        }
    }
}
impl From<TriggerSource> for AxisSource1D {
    fn from(value: TriggerSource) -> Self {
        Self::Trigger(value)
    }
}
impl From<GamepadTrigger> for AxisSource1D {
    fn from(value: GamepadTrigger) -> Self {
        Self::Trigger(value.into())
    }
}
impl From<ButtonSource> for AxisSource1D {
    fn from(value: ButtonSource) -> Self {
        Self::Trigger(value.into())
    }
}
impl From<KeyCode> for AxisSource1D {
    fn from(value: KeyCode) -> Self {
        Self::from(ButtonSource::from(value))
    }
}
impl From<MouseButton> for AxisSource1D {
    fn from(value: MouseButton) -> Self {
        Self::from(ButtonSource::from(value))
    }
}
impl From<GamepadButton> for AxisSource1D {
    fn from(value: GamepadButton) -> Self {
        Self::from(ButtonSource::from(value))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AxisSourceState1D {
    StickAxis {
        stick: GamepadStick,
        axis: Axis,
    },
    Axis {
        pos: TriggerSourceState,
        neg: TriggerSourceState,
    },
    Trigger(TriggerSourceState),
}
impl AxisSourceState1D {
    pub(crate) fn value(
        &mut self,
        state: &InputState,
    ) -> f32 {
        match self {
            Self::StickAxis { stick, axis } => state
                .gamepad_axis_signed_any(stick_axis_kind(*stick, *axis))
                .clamp(-1.0, 1.0),
            Self::Axis { pos, neg } => (pos.value(state) - neg.value(state)).clamp(-1.0, 1.0),
            Self::Trigger(source) => source.value(state),
        }
    }
}
impl From<AxisSource1D> for AxisSourceState1D {
    fn from(value: AxisSource1D) -> Self {
        match value {
            AxisSource1D::StickAxis { stick, axis } => Self::StickAxis { stick, axis },
            AxisSource1D::Axis { pos, neg } => Self::Axis {
                pos: TriggerSourceState::from(pos),
                neg: TriggerSourceState::from(neg),
            },
            AxisSource1D::Trigger(source) => Self::Trigger(TriggerSourceState::from(source)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum AxisBindingKind1D {
    Source(AxisSource1D),
    Differentiated(Box<DeltaBinding1D>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisBinding1D {
    kind: AxisBindingKind1D,
    value: AxisOptions1D,
    options: BindingOptions,
}
impl AxisBinding1D {
    pub fn new(
        source: impl Into<AxisSource1D>,
        value: AxisOptions1D,
    ) -> Self {
        Self {
            kind: AxisBindingKind1D::Source(source.into()),
            value,
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: impl Into<AxisSource1D>,
        value: AxisOptions1D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: AxisBindingKind1D::Source(source.into()),
            value,
            options,
        }
    }
    pub fn differentiated(
        binding: DeltaBinding1D,
        value: AxisOptions1D,
    ) -> Self {
        Self::differentiated_with_options(binding, value, BindingOptions::default())
    }
    pub fn differentiated_with_options(
        binding: DeltaBinding1D,
        value: AxisOptions1D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: AxisBindingKind1D::Differentiated(Box::new(binding)),
            value,
            options,
        }
    }
    pub fn source(&self) -> &AxisSource1D {
        match &self.kind {
            AxisBindingKind1D::Source(source) => source,
            AxisBindingKind1D::Differentiated(_) => panic!("differentiated axis binding has no axis source"),
        }
    }
    pub fn value(&self) -> &AxisOptions1D {
        &self.value
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AxisBindingRuntime1D {
    kind: AxisBindingRuntimeKind1D,
    value: AxisOptions1D,
    options: BindingOptionsRuntime,
}

#[derive(Debug, Clone, PartialEq)]
enum AxisBindingRuntimeKind1D {
    Source { source: AxisSourceState1D, sampled: f32 },
    Differentiated(Box<DeltaBindingRuntime1D>),
}

impl From<AxisBinding1D> for AxisBindingRuntime1D {
    fn from(binding: AxisBinding1D) -> Self {
        let kind = match binding.kind {
            AxisBindingKind1D::Source(source) => AxisBindingRuntimeKind1D::Source {
                source: AxisSourceState1D::from(source),
                sampled: 0.0,
            },
            AxisBindingKind1D::Differentiated(binding) => {
                AxisBindingRuntimeKind1D::Differentiated(Box::new(DeltaBindingRuntime1D::from(*binding)))
            },
        };
        Self {
            kind,
            value: binding.value,
            options: BindingOptionsRuntime::from(binding.options),
        }
    }
}

impl AxisBindingRuntime1D {
    pub(crate) fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.options.sample(state);
        match &mut self.kind {
            AxisBindingRuntimeKind1D::Source { source, sampled } => *sampled = source.value(state),
            AxisBindingRuntimeKind1D::Differentiated(binding) => binding.sample(state),
        }
    }
    pub(crate) fn value(&self) -> &AxisOptions1D {
        &self.value
    }
    pub(crate) fn is_differentiated(&self) -> bool {
        matches!(self.kind, AxisBindingRuntimeKind1D::Differentiated(_))
    }
    pub(crate) fn priority(&self) -> i32 {
        self.options.priority()
    }
    pub(crate) fn resolve(
        &self,
        delta: &DeltaFrame,
        dt: Duration,
    ) -> f32 {
        if !self.options.satisfied() {
            return 0.0;
        }
        let value = match &self.kind {
            AxisBindingRuntimeKind1D::Source { sampled, .. } => *sampled,
            AxisBindingRuntimeKind1D::Differentiated(binding) => {
                if dt == Duration::ZERO {
                    return 0.0;
                }
                binding.resolve(delta, dt) / dt.as_secs_f32()
            },
        };
        self.value.process(value)
    }
}

impl From<AxisSource1D> for AxisBinding1D {
    fn from(value: AxisSource1D) -> Self {
        Self::new(value, AxisOptions1D::default())
    }
}
impl From<TriggerSource> for AxisBinding1D {
    fn from(value: TriggerSource) -> Self {
        Self::from(AxisSource1D::from(value))
    }
}
impl From<GamepadTrigger> for AxisBinding1D {
    fn from(value: GamepadTrigger) -> Self {
        Self::from(AxisSource1D::from(value))
    }
}
impl From<ButtonSource> for AxisBinding1D {
    fn from(value: ButtonSource) -> Self {
        Self::from(AxisSource1D::from(value))
    }
}
impl From<KeyCode> for AxisBinding1D {
    fn from(value: KeyCode) -> Self {
        Self::from(AxisSource1D::from(value))
    }
}
impl From<MouseButton> for AxisBinding1D {
    fn from(value: MouseButton) -> Self {
        Self::from(AxisSource1D::from(value))
    }
}
impl From<GamepadButton> for AxisBinding1D {
    fn from(value: GamepadButton) -> Self {
        Self::from(AxisSource1D::from(value))
    }
}
