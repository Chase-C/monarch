use std::ops::RangeInclusive;
use std::time::Duration;

use crate::bindings::button::{ButtonSource, SustainedButtonInput};
use crate::bindings::curve::AxisCurve;
use crate::bindings::trigger::{TriggerInput, TriggerSource};
use crate::physical::{GamepadStick, GamepadTrigger};
use crate::state::InputState;

use super::axis::{Axis, remap_dead_zone_magnitude, stick_axis_kind, validate_axis_dead_zones};
use super::delta::{DeltaBinding1D, DeltaBindingRuntime1D, DeltaFrame};
use super::{BindingOptions, BindingRuntimeInfo, Preconditions, SampleBinding};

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
        let sign = value.signum();
        let magnitude = remap_dead_zone_magnitude(value.abs(), self.dead_zone, self.outer_dead_zone);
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
    forward_option_setters! {
        value;
        dead_zone(value: f32);
        outer_dead_zone(value: f32);
        curve(curve: AxisCurve);
        sensitivity(sensitivity: f32);
        invert(invert: bool);
        clamp(range: RangeInclusive<f32>);
        threshold(threshold: f32);
    }
    promote_to_binding! {
        AxisBinding1D;
        when(preconditions: impl Into<Preconditions>);
        priority(priority: i32);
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
    pub(crate) fn evaluated_value(
        &mut self,
        state: &InputState,
    ) -> f32 {
        let raw = match &mut self.kind {
            AxisInputKind1D::Source(AxisSource1D::StickAxis { stick, axis }) => state
                .gamepad_axis_signed_any(stick_axis_kind(*stick, *axis))
                .clamp(-1.0, 1.0),
            AxisInputKind1D::Axis { pos, neg } => {
                (pos.evaluated_value(state) - neg.evaluated_value(state)).clamp(-1.0, 1.0)
            },
            AxisInputKind1D::Trigger(source) => source.evaluated_value(state),
        };
        self.value.process(raw)
    }
}
impl_from_widening_chain! {
    AxisSource1D => AxisInput1D |value| { Self::new(value) }
    => AxisBinding1D |value| {
        Self {
            kind: AxisBindingKind1D::Input(value),
            options: BindingOptions::default(),
        }
    };
}
impl_from_widening_chain! {
    TriggerInput => AxisInput1D |value| { Self::trigger(value) };
}
impl_from_widening_via! {
    TriggerInput => AxisInput1D => [AxisBinding1D];
}
impl_from_widening_via! {
    TriggerSource => TriggerInput => [AxisInput1D, AxisBinding1D];
}
impl_from_widening_via! {
    GamepadTrigger => TriggerInput => [AxisInput1D, AxisBinding1D];
}
impl_from_widening_chain! {
    SustainedButtonInput => AxisInput1D |value| { Self::trigger(value) };
}
impl_from_widening_via! {
    SustainedButtonInput => AxisInput1D => [AxisBinding1D];
}
impl_from_widening_via! {
    ButtonSource => SustainedButtonInput => [AxisInput1D, AxisBinding1D];
}
pub fn stick_axis(
    stick: GamepadStick,
    axis: Axis,
) -> AxisInput1D {
    AxisInput1D::new(AxisSource1D::stick_axis(stick, axis))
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
#[derive(Debug)]
pub(crate) struct AxisBindingRuntime1D {
    kind: AxisRuntimeKind1D,
    options: BindingOptions,
    sampled: f32,
    satisfied: bool,
}

#[derive(Debug)]
enum AxisRuntimeKind1D {
    Input(AxisInput1D),
    Differentiated {
        runtime: Box<DeltaBindingRuntime1D>,
        value: AxisOptions1D,
    },
}

impl From<AxisBinding1D> for AxisBindingRuntime1D {
    fn from(binding: AxisBinding1D) -> Self {
        let kind = match binding.kind {
            AxisBindingKind1D::Input(input) => AxisRuntimeKind1D::Input(input),
            AxisBindingKind1D::Differentiated { binding, value } => AxisRuntimeKind1D::Differentiated {
                runtime: Box::new(DeltaBindingRuntime1D::from(*binding)),
                value,
            },
        };
        Self {
            kind,
            options: binding.options,
            sampled: 0.0,
            satisfied: false,
        }
    }
}

impl SampleBinding for AxisBindingRuntime1D {
    fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.satisfied = self.options.satisfied(state);
        match &mut self.kind {
            AxisRuntimeKind1D::Input(input) => self.sampled = input.evaluated_value(state),
            AxisRuntimeKind1D::Differentiated { runtime, .. } => runtime.sample(state),
        }
    }
}

impl BindingRuntimeInfo for AxisBindingRuntime1D {
    fn priority(&self) -> i32 {
        self.options.priority_value()
    }
    fn threshold(&self) -> f32 {
        self.value().threshold_value()
    }
    fn is_differentiated(&self) -> bool {
        matches!(self.kind, AxisRuntimeKind1D::Differentiated { .. })
    }
}

impl AxisBindingRuntime1D {
    fn value(&self) -> &AxisOptions1D {
        match &self.kind {
            AxisRuntimeKind1D::Input(input) => input.value(),
            AxisRuntimeKind1D::Differentiated { value, .. } => value,
        }
    }
    pub(crate) fn resolve(
        &self,
        delta: &DeltaFrame,
        dt: Duration,
    ) -> f32 {
        if !self.satisfied {
            return 0.0;
        }
        match &self.kind {
            AxisRuntimeKind1D::Input(_) => self.sampled,
            AxisRuntimeKind1D::Differentiated { runtime, value } => {
                if dt == Duration::ZERO {
                    return 0.0;
                }
                let sample = runtime.resolve(delta, dt) / dt.as_secs_f32();
                value.process(sample)
            },
        }
    }
}
