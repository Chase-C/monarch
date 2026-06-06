use crate::bindings::axis::magnitude;
use crate::bindings::axis1d::{AxisSource1D, AxisSourceState1D};
use crate::bindings::axis2d::{AxisSource2D, AxisSourceState2D};
use crate::bindings::delta::{DeltaFrame, DeltaSource1D, DeltaSource2D};
use crate::bindings::trigger::{TriggerSource, TriggerSourceState};
use crate::physical::{GamepadButton, GamepadTrigger, KeyCode, MouseButton};
use crate::state::InputState;

use super::options::{ButtonBindingOptions, ButtonBindingOptionsRuntime};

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
    Trigger(TriggerSource),
    Axis1D(AxisSource1D),
    Axis2D(AxisSource2D),
}
impl From<TriggerSource> for ThresholdSource {
    fn from(value: TriggerSource) -> Self {
        Self::Trigger(value)
    }
}
impl From<GamepadTrigger> for ThresholdSource {
    fn from(value: GamepadTrigger) -> Self {
        Self::Trigger(value.into())
    }
}
impl From<AxisSource1D> for ThresholdSource {
    fn from(value: AxisSource1D) -> Self {
        Self::Axis1D(value)
    }
}
impl From<AxisSource2D> for ThresholdSource {
    fn from(value: AxisSource2D) -> Self {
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
            Self::Delta2D(source) => magnitude(source.value(delta)),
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
pub enum SustainedButtonSource {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
    Threshold {
        source: Box<ThresholdSource>,
        hysteresis: Hysteresis,
    },
}
impl SustainedButtonSource {
    pub fn threshold(
        source: impl Into<ThresholdSource>,
        hysteresis: Hysteresis,
    ) -> Self {
        Self::Threshold {
            source: Box::new(source.into()),
            hysteresis,
        }
    }
}
impl From<KeyCode> for SustainedButtonSource {
    fn from(value: KeyCode) -> Self {
        Self::Key(value)
    }
}
impl From<MouseButton> for SustainedButtonSource {
    fn from(value: MouseButton) -> Self {
        Self::Mouse(value)
    }
}
impl From<GamepadButton> for SustainedButtonSource {
    fn from(value: GamepadButton) -> Self {
        Self::Gamepad(value)
    }
}
impl From<SustainedButtonSource> for ButtonSource {
    fn from(value: SustainedButtonSource) -> Self {
        match value {
            SustainedButtonSource::Key(key) => Self::Key(key),
            SustainedButtonSource::Mouse(button) => Self::Mouse(button),
            SustainedButtonSource::Gamepad(button) => Self::Gamepad(button),
            SustainedButtonSource::Threshold { source, hysteresis } => Self::Threshold { source, hysteresis },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ButtonSource {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
    Threshold {
        source: Box<ThresholdSource>,
        hysteresis: Hysteresis,
    },
    PerStep(PerStepSource),
}

impl ButtonSource {
    pub fn threshold(
        source: impl Into<ThresholdSource>,
        hysteresis: Hysteresis,
    ) -> Self {
        Self::Threshold {
            source: Box::new(source.into()),
            hysteresis,
        }
    }
    pub fn per_step(
        source: impl Into<StepSource>,
        threshold: f32,
    ) -> Self {
        Self::PerStep(PerStepSource::new(source, threshold))
    }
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
pub(crate) enum ButtonSourceState {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
    Threshold {
        source: Box<ThresholdSourceState>,
        hysteresis: Hysteresis,
        active: bool,
    },
    PerStep {
        source: Box<StepSource>,
        threshold: f32,
        accumulator: f32,
    },
}
impl ButtonSourceState {
    pub(crate) fn pressed(
        &mut self,
        state: &InputState,
    ) -> bool {
        match self {
            Self::Key(k) => state.key_held(*k),
            Self::Mouse(b) => state.mouse_button_held(*b),
            Self::Gamepad(b) => state.gamepad_button_held_any(*b),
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
            _ => 0,
        }
    }
    pub(crate) fn clear_pending(&mut self) {
        if let Self::PerStep { accumulator, .. } = self {
            *accumulator = 0.0;
        }
    }
}
impl From<SustainedButtonSource> for ButtonSourceState {
    fn from(value: SustainedButtonSource) -> Self {
        Self::from(ButtonSource::from(value))
    }
}
impl From<ButtonSource> for ButtonSourceState {
    fn from(value: ButtonSource) -> Self {
        match value {
            ButtonSource::Key(k) => Self::Key(k),
            ButtonSource::Mouse(b) => Self::Mouse(b),
            ButtonSource::Gamepad(b) => Self::Gamepad(b),
            ButtonSource::Threshold { source, hysteresis } => Self::Threshold {
                source: Box::new(ThresholdSourceState::from(*source)),
                hysteresis,
                active: false,
            },
            ButtonSource::PerStep(per_step) => Self::PerStep {
                source: per_step.source,
                threshold: per_step.threshold,
                accumulator: 0.0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ThresholdSourceState {
    Trigger(TriggerSourceState),
    Axis1D(AxisSourceState1D),
    Axis2D(AxisSourceState2D),
}
impl ThresholdSourceState {
    fn magnitude(
        &mut self,
        state: &InputState,
    ) -> f32 {
        match self {
            Self::Trigger(source) => source.value(state),
            Self::Axis1D(source) => source.value(state).abs(),
            Self::Axis2D(source) => magnitude(source.value(state)),
        }
    }
}
impl From<ThresholdSource> for ThresholdSourceState {
    fn from(value: ThresholdSource) -> Self {
        match value {
            ThresholdSource::Trigger(source) => Self::Trigger(TriggerSourceState::from(source)),
            ThresholdSource::Axis1D(source) => Self::Axis1D(AxisSourceState1D::from(source)),
            ThresholdSource::Axis2D(source) => Self::Axis2D(AxisSourceState2D::from(source)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ButtonPattern {
    Press(ButtonSource),
}
impl ButtonPattern {
    pub fn press(source: impl Into<ButtonSource>) -> Self {
        Self::Press(source.into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ButtonBinding {
    pattern: ButtonPattern,
    options: ButtonBindingOptions,
}
impl ButtonBinding {
    pub fn press(source: impl Into<ButtonSource>) -> Self {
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
    pub fn pattern(&self) -> &ButtonPattern {
        &self.pattern
    }
    pub fn options(&self) -> &ButtonBindingOptions {
        &self.options
    }
}
impl From<ButtonSource> for ButtonBinding {
    fn from(value: ButtonSource) -> Self {
        Self::press(value)
    }
}
impl From<KeyCode> for ButtonBinding {
    fn from(value: KeyCode) -> Self {
        Self::press(value)
    }
}
impl From<MouseButton> for ButtonBinding {
    fn from(value: MouseButton) -> Self {
        Self::press(value)
    }
}
impl From<GamepadButton> for ButtonBinding {
    fn from(value: GamepadButton) -> Self {
        Self::press(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ButtonPatternRuntime {
    Press(ButtonSourceState),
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
            ButtonPattern::Press(source) => ButtonPatternRuntime::Press(ButtonSourceState::from(source)),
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
