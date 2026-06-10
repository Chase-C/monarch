use std::ops::RangeInclusive;

use crate::physical::{GamepadAxisKind, GamepadTrigger};
use crate::state::InputState;

use super::axis::remap_dead_zone_magnitude;
use super::axis1d::{AxisInput1D, AxisInputState1D};
use super::button::{ButtonSource, SustainedButtonInput, SustainedButtonInputState};
use super::curve::AxisCurve;
use super::{BindingOptions, BindingOptionsRuntime, Preconditions};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TriggerOptions {
    dead_zone: f32,
    outer_dead_zone: f32,
    curve: AxisCurve,
    sensitivity: f32,
    clamp: Option<(f32, f32)>,
    threshold: f32,
}
impl Default for TriggerOptions {
    fn default() -> Self {
        Self {
            dead_zone: 0.0,
            outer_dead_zone: 0.0,
            curve: AxisCurve::Linear,
            sensitivity: 1.0,
            clamp: None,
            threshold: 0.01,
        }
    }
}
impl TriggerOptions {
    pub fn dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        validate_trigger_dead_zones(value, self.outer_dead_zone);
        self.dead_zone = value;
        self
    }
    pub fn outer_dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        validate_trigger_dead_zones(self.dead_zone, value);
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
        let mut value = remap_dead_zone_magnitude(value, self.dead_zone, self.outer_dead_zone);
        value = self.curve.apply(value);
        value *= self.sensitivity;
        if let Some((start, end)) = self.clamp {
            value = value.clamp(start, end);
        }
        value.clamp(0.0, 1.0)
    }
}

fn validate_trigger_dead_zones(
    dead_zone: f32,
    outer_dead_zone: f32,
) {
    assert!(dead_zone.is_finite() && (0.0..=1.0).contains(&dead_zone));
    assert!(outer_dead_zone.is_finite() && (0.0..=1.0).contains(&outer_dead_zone));
    assert!(dead_zone + outer_dead_zone < 1.0);
}

#[derive(Debug, Clone, PartialEq)]
pub enum TriggerSource {
    GamepadTrigger(GamepadTrigger),
}
impl_from_widening_chain! {
    GamepadTrigger => TriggerSource |value| { Self::GamepadTrigger(value) }
    => TriggerInput |value| { Self::new(value) }
    => TriggerBinding |value| {
        Self {
            input: value,
            options: BindingOptions::default(),
        }
    };
}

#[derive(Debug, Clone, PartialEq)]
pub enum TriggerInputKind {
    Source(TriggerSource),
    Button(SustainedButtonInput),
    PositiveHalf(Box<AxisInput1D>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TriggerInput {
    kind: TriggerInputKind,
    value: TriggerOptions,
}
impl TriggerInput {
    pub fn new(source: impl Into<TriggerSource>) -> Self {
        Self {
            kind: TriggerInputKind::Source(source.into()),
            value: TriggerOptions::default(),
        }
    }
    pub fn positive_half(axis: impl Into<AxisInput1D>) -> Self {
        Self {
            kind: TriggerInputKind::PositiveHalf(Box::new(axis.into())),
            value: TriggerOptions::default(),
        }
    }
    fn with_kind(kind: TriggerInputKind) -> Self {
        Self {
            kind,
            value: TriggerOptions::default(),
        }
    }
    forward_option_setters! {
        value;
        dead_zone(value: f32);
        outer_dead_zone(value: f32);
        curve(curve: AxisCurve);
        sensitivity(sensitivity: f32);
        clamp(range: RangeInclusive<f32>);
        threshold(threshold: f32);
    }
    promote_to_binding! {
        TriggerBinding;
        when(preconditions: impl Into<Preconditions>);
        priority(priority: i32);
    }
    pub fn kind(&self) -> &TriggerInputKind {
        &self.kind
    }
    pub fn value(&self) -> &TriggerOptions {
        &self.value
    }
}
impl_from_widening_chain! {
    SustainedButtonInput => TriggerInput |value| { Self::with_kind(TriggerInputKind::Button(value)) };
}
impl_from_widening_via! {
    ButtonSource => SustainedButtonInput => [TriggerInput, TriggerBinding];
}

pub fn trigger(trigger: GamepadTrigger) -> TriggerInput {
    TriggerInput::new(trigger)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TriggerInputStateKind {
    Source(TriggerSource),
    Button(SustainedButtonInputState),
    PositiveHalf(Box<AxisInputState1D>),
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TriggerInputState {
    kind: TriggerInputStateKind,
    value: TriggerOptions,
}
impl TriggerInputState {
    pub(crate) fn value(
        &mut self,
        state: &InputState,
    ) -> f32 {
        let raw = match &mut self.kind {
            TriggerInputStateKind::Source(TriggerSource::GamepadTrigger(trigger)) => {
                state.gamepad_axis_any(trigger_axis_kind(*trigger)).clamp(0.0, 1.0)
            },
            TriggerInputStateKind::Button(source) => {
                if source.pressed(state) {
                    1.0
                } else {
                    0.0
                }
            },
            TriggerInputStateKind::PositiveHalf(axis) => axis.value(state).max(0.0),
        };
        self.value.process(raw)
    }
}
impl From<TriggerInput> for TriggerInputState {
    fn from(value: TriggerInput) -> Self {
        let kind = match value.kind {
            TriggerInputKind::Source(source) => TriggerInputStateKind::Source(source),
            TriggerInputKind::Button(source) => TriggerInputStateKind::Button(SustainedButtonInputState::from(source)),
            TriggerInputKind::PositiveHalf(axis) => {
                TriggerInputStateKind::PositiveHalf(Box::new(AxisInputState1D::from(*axis)))
            },
        };
        Self {
            kind,
            value: value.value,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TriggerBinding {
    input: TriggerInput,
    options: BindingOptions,
}
impl TriggerBinding {
    pub fn new(
        input: impl Into<TriggerInput>,
        value: TriggerOptions,
    ) -> Self {
        let mut input = input.into();
        input.value = value;
        Self {
            input,
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        input: impl Into<TriggerInput>,
        value: TriggerOptions,
        options: BindingOptions,
    ) -> Self {
        let mut input = input.into();
        input.value = value;
        Self { input, options }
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
    pub fn input(&self) -> &TriggerInput {
        &self.input
    }
    pub fn value(&self) -> &TriggerOptions {
        self.input.value()
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
}
impl_from_widening_via! {
    SustainedButtonInput => TriggerInput => [TriggerBinding];
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TriggerBindingRuntime {
    input: TriggerInputState,
    value: TriggerOptions,
    options: BindingOptionsRuntime,
}
impl TriggerBindingRuntime {
    pub(crate) fn value(&self) -> &TriggerOptions {
        &self.value
    }
    pub(crate) fn priority(&self) -> i32 {
        self.options.priority()
    }
    pub(crate) fn resolve(
        &mut self,
        state: &InputState,
    ) -> f32 {
        self.options.sample(state);
        let value = self.input.value(state);
        if !self.options.satisfied() {
            return 0.0;
        }
        value
    }
}
impl From<TriggerBinding> for TriggerBindingRuntime {
    fn from(value: TriggerBinding) -> Self {
        Self {
            value: *value.input.value(),
            input: TriggerInputState::from(value.input),
            options: BindingOptionsRuntime::from(value.options),
        }
    }
}

fn trigger_axis_kind(trigger: GamepadTrigger) -> GamepadAxisKind {
    match trigger {
        GamepadTrigger::Left => GamepadAxisKind::LeftTrigger,
        GamepadTrigger::Right => GamepadAxisKind::RightTrigger,
        GamepadTrigger::Other(id) => GamepadAxisKind::Other(id),
    }
}
