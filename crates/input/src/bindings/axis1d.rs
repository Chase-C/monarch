use std::ops::RangeInclusive;
use std::time::Duration;

use crate::bindings::button::{ButtonSource, SustainedButtonInput};
use crate::bindings::curve::AxisCurve;
use crate::bindings::trigger::{TriggerInput, TriggerInputState, TriggerSource};
use crate::physical::{GamepadStick, GamepadTrigger};
use crate::state::InputState;

use super::axis::{Axis, stick_axis_kind, validate_axis_dead_zones};
use super::delta::{DeltaBinding1D, DeltaBindingRuntime1D, DeltaFrame};
use super::{BindingOptions, BindingOptionsRuntime, Preconditions};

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
}
impl AxisSource1D {
    pub fn stick_axis(
        stick: GamepadStick,
        axis: Axis,
    ) -> Self {
        Self::StickAxis { stick, axis }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AxisInputKind1D {
    Source(AxisSource1D),
    Axis { pos: TriggerInput, neg: TriggerInput },
    Trigger(TriggerInput),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisInput1D {
    kind: AxisInputKind1D,
    value: AxisOptions1D,
}
impl AxisInput1D {
    pub fn new(source: impl Into<AxisSource1D>) -> Self {
        Self {
            kind: AxisInputKind1D::Source(source.into()),
            value: AxisOptions1D::default(),
        }
    }
    pub fn axis(
        pos: impl Into<TriggerInput>,
        neg: impl Into<TriggerInput>,
    ) -> Self {
        Self {
            kind: AxisInputKind1D::Axis {
                pos: pos.into(),
                neg: neg.into(),
            },
            value: AxisOptions1D::default(),
        }
    }
    fn trigger(source: impl Into<TriggerInput>) -> Self {
        Self {
            kind: AxisInputKind1D::Trigger(source.into()),
            value: AxisOptions1D::default(),
        }
    }
    pub fn dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        self.value = self.value.dead_zone(value);
        self
    }
    pub fn outer_dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        self.value = self.value.outer_dead_zone(value);
        self
    }
    pub fn curve(
        mut self,
        curve: AxisCurve,
    ) -> Self {
        self.value = self.value.curve(curve);
        self
    }
    pub fn sensitivity(
        mut self,
        sensitivity: f32,
    ) -> Self {
        self.value = self.value.sensitivity(sensitivity);
        self
    }
    pub fn invert(
        mut self,
        invert: bool,
    ) -> Self {
        self.value = self.value.invert(invert);
        self
    }
    pub fn clamp(
        mut self,
        range: RangeInclusive<f32>,
    ) -> Self {
        self.value = self.value.clamp(range);
        self
    }
    pub fn threshold(
        mut self,
        threshold: f32,
    ) -> Self {
        self.value = self.value.threshold(threshold);
        self
    }
    pub fn when(
        self,
        preconditions: impl Into<Preconditions>,
    ) -> AxisBinding1D {
        AxisBinding1D::from(self).when(preconditions)
    }
    pub fn priority(
        self,
        priority: i32,
    ) -> AxisBinding1D {
        AxisBinding1D::from(self).priority(priority)
    }
    fn with_value(
        mut self,
        value: AxisOptions1D,
    ) -> Self {
        self.value = value;
        self
    }
    pub fn kind(&self) -> &AxisInputKind1D {
        &self.kind
    }
    pub fn value(&self) -> &AxisOptions1D {
        &self.value
    }
}
impl From<AxisSource1D> for AxisInput1D {
    fn from(value: AxisSource1D) -> Self {
        Self::new(value)
    }
}
impl From<TriggerInput> for AxisInput1D {
    fn from(value: TriggerInput) -> Self {
        Self::trigger(value)
    }
}
impl From<TriggerSource> for AxisInput1D {
    fn from(value: TriggerSource) -> Self {
        Self::trigger(value)
    }
}
impl From<GamepadTrigger> for AxisInput1D {
    fn from(value: GamepadTrigger) -> Self {
        Self::trigger(value)
    }
}
impl From<SustainedButtonInput> for AxisInput1D {
    fn from(value: SustainedButtonInput) -> Self {
        Self::trigger(value)
    }
}
impl From<ButtonSource> for AxisInput1D {
    fn from(value: ButtonSource) -> Self {
        Self::trigger(value)
    }
}
pub fn stick_axis(
    stick: GamepadStick,
    axis: Axis,
) -> AxisInput1D {
    AxisInput1D::new(AxisSource1D::stick_axis(stick, axis))
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AxisInputStateKind1D {
    Source(AxisSource1D),
    Axis {
        pos: TriggerInputState,
        neg: TriggerInputState,
    },
    Trigger(TriggerInputState),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AxisInputState1D {
    kind: AxisInputStateKind1D,
    value: AxisOptions1D,
}
impl AxisInputState1D {
    pub(crate) fn value(
        &mut self,
        state: &InputState,
    ) -> f32 {
        let raw = match &mut self.kind {
            AxisInputStateKind1D::Source(AxisSource1D::StickAxis { stick, axis }) => state
                .gamepad_axis_signed_any(stick_axis_kind(*stick, *axis))
                .clamp(-1.0, 1.0),
            AxisInputStateKind1D::Axis { pos, neg } => {
                (pos.value(state) - neg.value(state)).clamp(-1.0, 1.0)
            },
            AxisInputStateKind1D::Trigger(source) => source.value(state),
        };
        self.value.process(raw)
    }
}
impl From<AxisInput1D> for AxisInputState1D {
    fn from(value: AxisInput1D) -> Self {
        let kind = match value.kind {
            AxisInputKind1D::Source(source) => AxisInputStateKind1D::Source(source),
            AxisInputKind1D::Axis { pos, neg } => AxisInputStateKind1D::Axis {
                pos: TriggerInputState::from(pos),
                neg: TriggerInputState::from(neg),
            },
            AxisInputKind1D::Trigger(source) => AxisInputStateKind1D::Trigger(TriggerInputState::from(source)),
        };
        Self {
            kind,
            value: value.value,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
enum AxisBindingKind1D {
    Input(AxisInput1D),
    Differentiated {
        binding: Box<DeltaBinding1D>,
        value: AxisOptions1D,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisBinding1D {
    kind: AxisBindingKind1D,
    options: BindingOptions,
}
impl AxisBinding1D {
    pub fn new(
        source: impl Into<AxisInput1D>,
        value: AxisOptions1D,
    ) -> Self {
        Self {
            kind: AxisBindingKind1D::Input(source.into().with_value(value)),
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: impl Into<AxisInput1D>,
        value: AxisOptions1D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: AxisBindingKind1D::Input(source.into().with_value(value)),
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
            kind: AxisBindingKind1D::Differentiated {
                binding: Box::new(binding),
                value,
            },
            options,
        }
    }
    pub fn input(&self) -> &AxisInput1D {
        match &self.kind {
            AxisBindingKind1D::Input(input) => input,
            AxisBindingKind1D::Differentiated { .. } => panic!("differentiated axis binding has no axis input"),
        }
    }
    pub fn value(&self) -> &AxisOptions1D {
        match &self.kind {
            AxisBindingKind1D::Input(input) => input.value(),
            AxisBindingKind1D::Differentiated { value, .. } => value,
        }
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
    pub fn when(
        mut self,
        preconditions: impl Into<Preconditions>,
    ) -> Self {
        self.options = self.options.preconditions(preconditions.into());
        self
    }
    pub fn priority(
        mut self,
        priority: i32,
    ) -> Self {
        self.options = self.options.priority(priority);
        self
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
    Input { input: AxisInputState1D, sampled: f32 },
    Differentiated(Box<DeltaBindingRuntime1D>),
}

impl From<AxisBinding1D> for AxisBindingRuntime1D {
    fn from(binding: AxisBinding1D) -> Self {
        let value = *binding.value();
        let kind = match binding.kind {
            AxisBindingKind1D::Input(input) => AxisBindingRuntimeKind1D::Input {
                input: AxisInputState1D::from(input),
                sampled: 0.0,
            },
            AxisBindingKind1D::Differentiated { binding, .. } => {
                AxisBindingRuntimeKind1D::Differentiated(Box::new(DeltaBindingRuntime1D::from(*binding)))
            },
        };
        Self {
            kind,
            value,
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
            AxisBindingRuntimeKind1D::Input { input, sampled } => *sampled = input.value(state),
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
        match &self.kind {
            AxisBindingRuntimeKind1D::Input { sampled, .. } => *sampled,
            AxisBindingRuntimeKind1D::Differentiated(binding) => {
                if dt == Duration::ZERO {
                    return 0.0;
                }
                let value = binding.resolve(delta, dt) / dt.as_secs_f32();
                self.value.process(value)
            },
        }
    }
}

impl From<AxisInput1D> for AxisBinding1D {
    fn from(value: AxisInput1D) -> Self {
        Self {
            kind: AxisBindingKind1D::Input(value),
            options: BindingOptions::default(),
        }
    }
}
impl From<AxisSource1D> for AxisBinding1D {
    fn from(value: AxisSource1D) -> Self {
        Self::from(AxisInput1D::from(value))
    }
}
impl From<TriggerInput> for AxisBinding1D {
    fn from(value: TriggerInput) -> Self {
        Self::from(AxisInput1D::from(value))
    }
}
impl From<TriggerSource> for AxisBinding1D {
    fn from(value: TriggerSource) -> Self {
        Self::from(AxisInput1D::from(value))
    }
}
impl From<GamepadTrigger> for AxisBinding1D {
    fn from(value: GamepadTrigger) -> Self {
        Self::from(AxisInput1D::from(value))
    }
}
impl From<SustainedButtonInput> for AxisBinding1D {
    fn from(value: SustainedButtonInput) -> Self {
        Self::from(AxisInput1D::from(value))
    }
}
impl From<ButtonSource> for AxisBinding1D {
    fn from(value: ButtonSource) -> Self {
        Self::from(AxisInput1D::from(value))
    }
}
