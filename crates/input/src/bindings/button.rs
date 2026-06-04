use crate::bindings::axis::magnitude;
use crate::bindings::axis1d::{AxisSource1D, AxisSourceState1D};
use crate::bindings::axis2d::{AxisSource2D, AxisSourceState2D};
use crate::bindings::trigger::{TriggerSource, TriggerSourceState};
use crate::physical::{GamepadButton, GamepadTrigger, KeyCode, MouseButton};
use crate::state::InputState;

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
pub enum ButtonSource {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
    Threshold {
        source: Box<ThresholdSource>,
        hysteresis: Hysteresis,
    },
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
        }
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
    pub pattern: ButtonPattern,
}
impl ButtonBinding {
    pub fn press(source: impl Into<ButtonSource>) -> Self {
        Self {
            pattern: ButtonPattern::press(source),
        }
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
    pub(crate) pattern: ButtonPatternRuntime,
}
impl From<ButtonBinding> for ButtonBindingRuntime {
    fn from(value: ButtonBinding) -> Self {
        let pattern = match value.pattern {
            ButtonPattern::Press(source) => ButtonPatternRuntime::Press(ButtonSourceState::from(source)),
        };
        Self { pattern }
    }
}
