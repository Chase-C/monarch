use std::ops::RangeInclusive;

use crate::physical::{GamepadAxisKind, GamepadButton, GamepadTrigger, KeyCode, MouseButton};
use crate::state::InputState;

use super::axis1d::{AxisSource1D, AxisSourceState1D};
use super::button::{ButtonSource, ButtonSourceState};
use super::curve::AxisCurve;
use super::{BindingOptions, BindingOptionsRuntime};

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
        assert!(self.dead_zone + self.outer_dead_zone < 1.0);
        let mut value = value.clamp(0.0, 1.0);
        if value <= self.dead_zone {
            value = 0.0;
        } else if value >= 1.0 - self.outer_dead_zone {
            value = 1.0;
        } else {
            value = (value - self.dead_zone) / (1.0 - self.dead_zone - self.outer_dead_zone);
        }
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
    Button(ButtonSource),
    PositiveHalf(Box<AxisSource1D>),
}
impl TriggerSource {
    pub fn trigger(trigger: GamepadTrigger) -> Self {
        Self::GamepadTrigger(trigger)
    }
    pub fn positive_half(axis: impl Into<AxisSource1D>) -> Self {
        Self::PositiveHalf(Box::new(axis.into()))
    }
}
impl From<GamepadTrigger> for TriggerSource {
    fn from(value: GamepadTrigger) -> Self {
        Self::GamepadTrigger(value)
    }
}
impl From<ButtonSource> for TriggerSource {
    fn from(value: ButtonSource) -> Self {
        Self::Button(value)
    }
}
impl From<KeyCode> for TriggerSource {
    fn from(value: KeyCode) -> Self {
        Self::Button(value.into())
    }
}
impl From<MouseButton> for TriggerSource {
    fn from(value: MouseButton) -> Self {
        Self::Button(value.into())
    }
}
impl From<GamepadButton> for TriggerSource {
    fn from(value: GamepadButton) -> Self {
        Self::Button(value.into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TriggerSourceState {
    GamepadTrigger(GamepadTrigger),
    Button(ButtonSourceState),
    PositiveHalf(Box<AxisSourceState1D>),
}
impl TriggerSourceState {
    pub(crate) fn value(
        &mut self,
        state: &InputState,
    ) -> f32 {
        match self {
            Self::GamepadTrigger(trigger) => state.gamepad_axis_any(trigger_axis_kind(*trigger)).clamp(0.0, 1.0),
            Self::Button(source) => {
                if source.pressed(state) {
                    1.0
                } else {
                    0.0
                }
            },
            Self::PositiveHalf(axis) => axis.value(state).max(0.0),
        }
    }
}
impl From<TriggerSource> for TriggerSourceState {
    fn from(value: TriggerSource) -> Self {
        match value {
            TriggerSource::GamepadTrigger(trigger) => Self::GamepadTrigger(trigger),
            TriggerSource::Button(source) => Self::Button(ButtonSourceState::from(source)),
            TriggerSource::PositiveHalf(axis) => Self::PositiveHalf(Box::new(AxisSourceState1D::from(*axis))),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TriggerBinding {
    source: TriggerSource,
    value: TriggerOptions,
    options: BindingOptions,
}
impl TriggerBinding {
    pub fn new(
        source: impl Into<TriggerSource>,
        value: TriggerOptions,
    ) -> Self {
        Self {
            source: source.into(),
            value,
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: impl Into<TriggerSource>,
        value: TriggerOptions,
        options: BindingOptions,
    ) -> Self {
        Self {
            source: source.into(),
            value,
            options,
        }
    }
    pub fn source(&self) -> &TriggerSource {
        &self.source
    }
    pub fn value(&self) -> &TriggerOptions {
        &self.value
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
}
impl From<TriggerSource> for TriggerBinding {
    fn from(value: TriggerSource) -> Self {
        Self::new(value, TriggerOptions::default())
    }
}
impl From<GamepadTrigger> for TriggerBinding {
    fn from(value: GamepadTrigger) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<ButtonSource> for TriggerBinding {
    fn from(value: ButtonSource) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<KeyCode> for TriggerBinding {
    fn from(value: KeyCode) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<MouseButton> for TriggerBinding {
    fn from(value: MouseButton) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<GamepadButton> for TriggerBinding {
    fn from(value: GamepadButton) -> Self {
        Self::from(TriggerSource::from(value))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TriggerBindingRuntime {
    source: TriggerSourceState,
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
        if !self.options.satisfied() {
            return 0.0;
        }
        let value = self.source.value(state);
        self.value.process(value)
    }
}
impl From<TriggerBinding> for TriggerBindingRuntime {
    fn from(value: TriggerBinding) -> Self {
        Self {
            source: TriggerSourceState::from(value.source),
            value: value.value,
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
