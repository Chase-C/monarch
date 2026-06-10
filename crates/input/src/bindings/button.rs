use crate::bindings::axis::SignalValue;
use crate::bindings::axis1d::{AxisInput1D, AxisInputState1D, AxisSource1D};
use crate::bindings::axis2d::{AxisInput2D, AxisInputState2D, AxisSource2D};
use crate::bindings::delta::{DeltaFrame, DeltaSource1D, DeltaSource2D};
use crate::bindings::trigger::{TriggerInput, TriggerInputState, TriggerSource};
use crate::physical::{GamepadButton, GamepadTrigger, KeyCode, MouseButton};
use crate::state::InputState;

use super::options::{ButtonBindingOptions, ButtonBindingOptionsRuntime, Preconditions};

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Hysteresis {
    press: f32,
    release: f32,
}
impl Hysteresis {
    pub fn new(
        press: f32,
        release: f32,
    ) -> Self {
        validate_hysteresis(press, release);
        Self { press, release }
    }
    pub fn press(&self) -> f32 {
        self.press
    }
    pub fn release(&self) -> f32 {
        self.release
    }
}

fn validate_hysteresis(
    press: f32,
    release: f32,
) {
    assert!(press.is_finite() && press >= 0.0);
    assert!(release.is_finite() && release >= 0.0);
    assert!(release <= press);
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThresholdSource {
    Trigger(TriggerInput),
    Axis1D(AxisInput1D),
    Axis2D(AxisInput2D),
}
impl From<TriggerInput> for ThresholdSource {
    fn from(value: TriggerInput) -> Self {
        Self::Trigger(value)
    }
}
impl From<TriggerSource> for ThresholdSource {
    fn from(value: TriggerSource) -> Self {
        Self::Trigger(value.into())
    }
}
impl From<GamepadTrigger> for ThresholdSource {
    fn from(value: GamepadTrigger) -> Self {
        Self::Trigger(value.into())
    }
}
impl From<AxisSource1D> for ThresholdSource {
    fn from(value: AxisSource1D) -> Self {
        Self::Axis1D(value.into())
    }
}
impl From<AxisInput1D> for ThresholdSource {
    fn from(value: AxisInput1D) -> Self {
        Self::Axis1D(value)
    }
}
impl From<AxisSource2D> for ThresholdSource {
    fn from(value: AxisSource2D) -> Self {
        Self::Axis2D(value.into())
    }
}
impl From<AxisInput2D> for ThresholdSource {
    fn from(value: AxisInput2D) -> Self {
        Self::Axis2D(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepSource {
    Delta1D(DeltaSource1D),
    Delta2D(DeltaSource2D),
}
impl From<DeltaSource1D> for StepSource {
    fn from(value: DeltaSource1D) -> Self {
        Self::Delta1D(value)
    }
}
impl From<DeltaSource2D> for StepSource {
    fn from(value: DeltaSource2D) -> Self {
        Self::Delta2D(value)
    }
}
impl StepSource {
    pub(crate) fn value(
        &self,
        delta: &DeltaFrame,
    ) -> f32 {
        match self {
            Self::Delta1D(source) => source.value(delta),
            Self::Delta2D(source) => source.value(delta).magnitude(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerStepSource {
    source: Box<StepSource>,
    threshold: f32,
}
impl PerStepSource {
    pub fn new(
        source: impl Into<StepSource>,
        threshold: f32,
    ) -> Self {
        assert!(threshold.is_finite() && threshold > 0.0);
        Self {
            source: Box::new(source.into()),
            threshold,
        }
    }
    pub fn source(&self) -> &StepSource {
        &self.source
    }
    pub fn threshold(&self) -> f32 {
        self.threshold
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ButtonSource {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
}
impl From<KeyCode> for ButtonSource {
    fn from(value: KeyCode) -> Self {
        Self::Key(value)
    }
}
impl From<MouseButton> for ButtonSource {
    fn from(value: MouseButton) -> Self {
        Self::Mouse(value)
    }
}
impl From<GamepadButton> for ButtonSource {
    fn from(value: GamepadButton) -> Self {
        Self::Gamepad(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SustainedButtonInput {
    Source(ButtonSource),
    Threshold {
        source: Box<ThresholdSource>,
        hysteresis: Hysteresis,
    },
}
impl SustainedButtonInput {
    pub fn source(source: impl Into<ButtonSource>) -> Self {
        Self::Source(source.into())
    }
    pub fn threshold(
        source: impl Into<ThresholdSource>,
        hysteresis: Hysteresis,
    ) -> Self {
        Self::Threshold {
            source: Box::new(source.into()),
            hysteresis,
        }
    }
    pub fn when(
        self,
        preconditions: impl Into<Preconditions>,
    ) -> ButtonBinding {
        ButtonInput::from(self).when(preconditions)
    }
    pub fn priority(
        self,
        priority: i32,
    ) -> ButtonBinding {
        ButtonInput::from(self).priority(priority)
    }
}
impl From<ButtonSource> for SustainedButtonInput {
    fn from(value: ButtonSource) -> Self {
        Self::Source(value)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub enum ButtonInput {
    Sustained(SustainedButtonInput),
    PerStep(PerStepSource),
}
impl ButtonInput {
    pub fn sustained(source: impl Into<SustainedButtonInput>) -> Self {
        Self::Sustained(source.into())
    }
    pub fn per_step(
        source: impl Into<StepSource>,
        threshold: f32,
    ) -> Self {
        Self::PerStep(PerStepSource::new(source, threshold))
    }
    pub fn when(
        self,
        preconditions: impl Into<Preconditions>,
    ) -> ButtonBinding {
        ButtonBinding::from(self).when(preconditions)
    }
    pub fn priority(
        self,
        priority: i32,
    ) -> ButtonBinding {
        ButtonBinding::from(self).priority(priority)
    }
}
impl From<SustainedButtonInput> for ButtonInput {
    fn from(value: SustainedButtonInput) -> Self {
        Self::Sustained(value)
    }
}
impl From<ButtonSource> for ButtonInput {
    fn from(value: ButtonSource) -> Self {
        Self::Sustained(value.into())
    }
}
pub fn key(code: KeyCode) -> SustainedButtonInput {
    ButtonSource::Key(code).into()
}

pub fn mouse_button(button: MouseButton) -> SustainedButtonInput {
    ButtonSource::Mouse(button).into()
}

pub fn gamepad_button(button: GamepadButton) -> SustainedButtonInput {
    ButtonSource::Gamepad(button).into()
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SustainedButtonInputState {
    Source(ButtonSource),
    Threshold {
        source: Box<ThresholdSourceState>,
        hysteresis: Hysteresis,
        active: bool,
    },
}
impl SustainedButtonInputState {
    pub(crate) fn pressed(
        &mut self,
        state: &InputState,
    ) -> bool {
        match self {
            Self::Source(ButtonSource::Key(k)) => state.key_held(*k),
            Self::Source(ButtonSource::Mouse(b)) => state.mouse_button_held(*b),
            Self::Source(ButtonSource::Gamepad(b)) => state.gamepad_button_held_any(*b),
            Self::Threshold {
                source,
                hysteresis,
                active,
            } => {
                let magnitude = source.magnitude(state);
                if *active {
                    if magnitude <= hysteresis.release() {
                        *active = false;
                    }
                } else if magnitude > hysteresis.press() {
                    *active = true;
                }
                *active
            },
        }
    }
}
impl From<SustainedButtonInput> for SustainedButtonInputState {
    fn from(value: SustainedButtonInput) -> Self {
        match value {
            SustainedButtonInput::Source(source) => Self::Source(source),
            SustainedButtonInput::Threshold { source, hysteresis } => Self::Threshold {
                source: Box::new(ThresholdSourceState::from(*source)),
                hysteresis,
                active: false,
            },
        }
    }
}
impl From<ButtonSource> for SustainedButtonInputState {
    fn from(value: ButtonSource) -> Self {
        Self::from(SustainedButtonInput::from(value))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ButtonInputState {
    Sustained(SustainedButtonInputState),
    PerStep {
        source: Box<StepSource>,
        threshold: f32,
        accumulator: f32,
    },
}
impl ButtonInputState {
    pub(crate) fn pressed(
        &mut self,
        state: &InputState,
    ) -> bool {
        match self {
            Self::Sustained(source) => source.pressed(state),
            Self::PerStep { .. } => false,
        }
    }
    pub(crate) fn steps(
        &mut self,
        delta: &DeltaFrame,
    ) -> usize {
        match self {
            Self::PerStep {
                source,
                threshold,
                accumulator,
            } => {
                *accumulator += source.value(delta);
                let mut steps = 0;
                while accumulator.abs() >= *threshold {
                    steps += 1;
                    *accumulator -= (*threshold).copysign(*accumulator);
                }
                steps
            },
            Self::Sustained(_) => 0,
        }
    }
    pub(crate) fn clear_pending(&mut self) {
        if let Self::PerStep { accumulator, .. } = self {
            *accumulator = 0.0;
        }
    }
}
impl From<ButtonInput> for ButtonInputState {
    fn from(value: ButtonInput) -> Self {
        match value {
            ButtonInput::Sustained(source) => Self::Sustained(SustainedButtonInputState::from(source)),
            ButtonInput::PerStep(per_step) => Self::PerStep {
                source: per_step.source,
                threshold: per_step.threshold,
                accumulator: 0.0,
            },
        }
    }
}
impl From<SustainedButtonInput> for ButtonInputState {
    fn from(value: SustainedButtonInput) -> Self {
        Self::from(ButtonInput::from(value))
    }
}
impl From<ButtonSource> for ButtonInputState {
    fn from(value: ButtonSource) -> Self {
        Self::from(ButtonInput::from(value))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ThresholdSourceState {
    Trigger(TriggerInputState),
    Axis1D(AxisInputState1D),
    Axis2D(AxisInputState2D),
}
impl ThresholdSourceState {
    fn magnitude(
        &mut self,
        state: &InputState,
    ) -> f32 {
        match self {
            Self::Trigger(source) => source.value(state),
            Self::Axis1D(source) => source.value(state).abs(),
            Self::Axis2D(source) => source.value(state).magnitude(),
        }
    }
}
impl From<ThresholdSource> for ThresholdSourceState {
    fn from(value: ThresholdSource) -> Self {
        match value {
            ThresholdSource::Trigger(source) => Self::Trigger(TriggerInputState::from(source)),
            ThresholdSource::Axis1D(source) => Self::Axis1D(AxisInputState1D::from(source)),
            ThresholdSource::Axis2D(source) => Self::Axis2D(AxisInputState2D::from(source)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ButtonPattern {
    Press(ButtonInput),
}
impl ButtonPattern {
    pub fn press(source: impl Into<ButtonInput>) -> Self {
        Self::Press(source.into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ButtonBinding {
    pattern: ButtonPattern,
    options: ButtonBindingOptions,
}
impl ButtonBinding {
    pub fn press(source: impl Into<ButtonInput>) -> Self {
        Self {
            pattern: ButtonPattern::press(source),
            options: ButtonBindingOptions::default(),
        }
    }
    pub fn with_options(
        pattern: ButtonPattern,
        options: ButtonBindingOptions,
    ) -> Self {
        Self { pattern, options }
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
    pub fn pattern(&self) -> &ButtonPattern {
        &self.pattern
    }
    pub fn options(&self) -> &ButtonBindingOptions {
        &self.options
    }
}
impl From<ButtonInput> for ButtonBinding {
    fn from(value: ButtonInput) -> Self {
        Self::press(value)
    }
}
impl From<SustainedButtonInput> for ButtonBinding {
    fn from(value: SustainedButtonInput) -> Self {
        Self::press(value)
    }
}
impl From<ButtonSource> for ButtonBinding {
    fn from(value: ButtonSource) -> Self {
        Self::press(value)
    }
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ButtonPatternRuntime {
    Press(ButtonInputState),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ButtonBindingRuntime {
    pattern: ButtonPatternRuntime,
    options: ButtonBindingOptionsRuntime,
    previous_down: bool,
    active: bool,
    declaration_order: usize,
}
impl ButtonBindingRuntime {
    pub(crate) fn priority(&self) -> i32 {
        self.options.priority()
    }
    pub(crate) fn declaration_order(&self) -> usize {
        self.declaration_order
    }
    pub(crate) fn set_declaration_order(
        &mut self,
        declaration_order: usize,
    ) {
        self.declaration_order = declaration_order;
    }
    pub(crate) fn clear_pending(&mut self) {
        match &mut self.pattern {
            ButtonPatternRuntime::Press(source) => source.clear_pending(),
        }
    }
    pub(crate) fn update_current(
        &mut self,
        state: &InputState,
    ) -> bool {
        let source = match &mut self.pattern {
            ButtonPatternRuntime::Press(source) => source,
        };
        let down = source.pressed(state);
        let gated = self.options.satisfied(state);
        let edge = down && !self.previous_down;
        self.active = down && gated && (self.active || edge);
        self.previous_down = down;
        self.active
    }
    pub(crate) fn steps(
        &mut self,
        state: &InputState,
        delta: &DeltaFrame,
    ) -> usize {
        let source = match &mut self.pattern {
            ButtonPatternRuntime::Press(source) => source,
        };
        if self.options.satisfied(state) {
            source.steps(delta)
        } else {
            source.clear_pending();
            0
        }
    }
}
impl From<ButtonBinding> for ButtonBindingRuntime {
    fn from(value: ButtonBinding) -> Self {
        let pattern = match value.pattern {
            ButtonPattern::Press(source) => ButtonPatternRuntime::Press(ButtonInputState::from(source)),
        };
        Self {
            pattern,
            options: ButtonBindingOptionsRuntime::from(value.options),
            previous_down: false,
            active: false,
            declaration_order: 0,
        }
    }
}
