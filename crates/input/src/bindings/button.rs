use crate::bindings::axis::SignalValue;
use crate::bindings::axis1d::{AxisInput1D, AxisSource1D};
use crate::bindings::axis2d::{AxisInput2D, AxisSource2D};
use crate::bindings::delta::{DeltaFrame, DeltaSource1D, DeltaSource2D};
use crate::bindings::trigger::{TriggerInput, TriggerSource};
use crate::physical::{GamepadButton, GamepadTrigger, KeyCode, MouseButton};
use crate::state::InputState;

use super::RuntimeState;
use super::options::{ButtonBindingOptions, Preconditions};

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
impl ThresholdSource {
    fn magnitude(
        &mut self,
        state: &InputState,
    ) -> f32 {
        match self {
            Self::Trigger(source) => source.evaluated_value(state),
            Self::Axis1D(source) => source.evaluated_value(state).abs(),
            Self::Axis2D(source) => source.evaluated_value(state).magnitude(),
        }
    }
}
impl_from_widening_chain! {
    TriggerInput => ThresholdSource |value| { Self::Trigger(value) };
}
impl_from_widening_via! {
    TriggerSource => TriggerInput => [ThresholdSource];
}
impl_from_widening_via! {
    GamepadTrigger => TriggerInput => [ThresholdSource];
}
impl_from_widening_chain! {
    AxisInput1D => ThresholdSource |value| { Self::Axis1D(value) };
}
impl_from_widening_via! {
    AxisSource1D => AxisInput1D => [ThresholdSource];
}
impl_from_widening_chain! {
    AxisInput2D => ThresholdSource |value| { Self::Axis2D(value) };
}
impl_from_widening_via! {
    AxisSource2D => AxisInput2D => [ThresholdSource];
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepSource {
    Delta1D(DeltaSource1D),
    Delta2D(DeltaSource2D),
}
impl_from_widening_chain! {
    DeltaSource1D => StepSource |value| { Self::Delta1D(value) };
}
impl_from_widening_chain! {
    DeltaSource2D => StepSource |value| { Self::Delta2D(value) };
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
    accumulator: RuntimeState<f32>,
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
            accumulator: RuntimeState::default(),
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
impl_from_widening_chain! {
    KeyCode => ButtonSource |value| { Self::Key(value) };
}
impl_from_widening_chain! {
    MouseButton => ButtonSource |value| { Self::Mouse(value) };
}
impl_from_widening_chain! {
    GamepadButton => ButtonSource |value| { Self::Gamepad(value) };
}

// `Threshold::active` is crate-private `RuntimeState`, which leaks into this
// public enum: external code can still match the variant with `..` and construct
// it through `threshold()`, but struct-literal syntax is intentionally unavailable
// so descriptors can only be created with default runtime state.
#[allow(private_interfaces)]
#[derive(Debug, Clone, PartialEq)]
pub enum SustainedButtonInput {
    Source(ButtonSource),
    Threshold {
        source: Box<ThresholdSource>,
        hysteresis: Hysteresis,
        active: RuntimeState<bool>,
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
            active: RuntimeState::default(),
        }
    }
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
                if active.0 {
                    if magnitude <= hysteresis.release() {
                        active.0 = false;
                    }
                } else if magnitude > hysteresis.press() {
                    active.0 = true;
                }
                active.0
            },
        }
    }
    promote_to_binding! {
        ButtonBinding;
        when(preconditions: impl Into<Preconditions>);
        priority(priority: i32);
    }
}
impl_from_widening_chain! {
    ButtonSource => SustainedButtonInput |value| { Self::Source(value) }
    => ButtonInput |value| { Self::Sustained(value) }
    => ButtonBinding |value| { Self::press(value) };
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
    pub(crate) fn pressed(
        &mut self,
        state: &InputState,
    ) -> bool {
        match self {
            Self::Sustained(source) => source.pressed(state),
            Self::PerStep(_) => false,
        }
    }
    pub(crate) fn steps(
        &mut self,
        delta: &DeltaFrame,
    ) -> usize {
        match self {
            Self::PerStep(source) => {
                source.accumulator.0 += source.source.value(delta);
                let mut steps = 0;
                while source.accumulator.0.abs() >= source.threshold {
                    steps += 1;
                    source.accumulator.0 -= source.threshold.copysign(source.accumulator.0);
                }
                steps
            },
            Self::Sustained(_) => 0,
        }
    }
    pub(crate) fn clear_pending(&mut self) {
        if let Self::PerStep(source) = self {
            source.accumulator.0 = 0.0;
        }
    }
    promote_to_binding! {
        ButtonBinding;
        when(preconditions: impl Into<Preconditions>);
        priority(priority: i32);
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

#[derive(Debug)]
pub(crate) struct ButtonBindingRuntime {
    binding: ButtonBinding,
    previous_down: bool,
    active: bool,
    declaration_order: usize,
}
impl ButtonBindingRuntime {
    pub(crate) fn priority(&self) -> i32 {
        self.binding.options.priority_value()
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
        let ButtonPattern::Press(source) = &mut self.binding.pattern;
        source.clear_pending();
    }
    pub(crate) fn update_current(
        &mut self,
        state: &InputState,
    ) -> bool {
        let ButtonPattern::Press(source) = &mut self.binding.pattern;
        let down = source.pressed(state);
        let gated = self.binding.options.satisfied(state);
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
        let ButtonPattern::Press(source) = &mut self.binding.pattern;
        if self.binding.options.satisfied(state) {
            source.steps(delta)
        } else {
            source.clear_pending();
            0
        }
    }
}
impl From<ButtonBinding> for ButtonBindingRuntime {
    fn from(binding: ButtonBinding) -> Self {
        Self {
            binding,
            previous_down: false,
            active: false,
            declaration_order: 0,
        }
    }
}
