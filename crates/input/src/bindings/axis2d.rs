use std::ops::RangeInclusive;
use std::time::Duration;

use crate::bindings::curve::AxisCurve;
use crate::physical::{GamepadStick, KeyCode};
use crate::state::InputState;

use super::axis::{Axis, assert_dead_zone, magnitude, stick_axis_kind, validate_axis_dead_zones};
use super::axis1d::{AxisSource1D, AxisSourceState1D};
use super::button::key;
use super::delta::{DeltaBinding2D, DeltaBindingRuntime2D, DeltaFrame};
use super::{BindingOptions, BindingOptionsRuntime};

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DeadZone2D {
    Radial(f32),
    PerAxis(f32),
}
impl DeadZone2D {
    pub fn radial(value: f32) -> Self {
        assert_dead_zone(value);
        Self::Radial(value)
    }
    pub fn per_axis(value: f32) -> Self {
        assert_dead_zone(value);
        Self::PerAxis(value)
    }
}
impl Default for DeadZone2D {
    fn default() -> Self {
        Self::Radial(0.0)
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AxisClamp2D {
    x: Option<(f32, f32)>,
    y: Option<(f32, f32)>,
}
impl AxisClamp2D {
    pub fn new(
        x: Option<RangeInclusive<f32>>,
        y: Option<RangeInclusive<f32>>,
    ) -> Self {
        Self {
            x: x.map(validate_range),
            y: y.map(validate_range),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AxisOptions2D {
    dead_zone: DeadZone2D,
    outer_dead_zone: f32,
    curve: AxisCurve,
    sensitivity: f32,
    invert_x: bool,
    invert_y: bool,
    clamp: Option<AxisClamp2D>,
    normalize: bool,
    threshold: f32,
}
impl Default for AxisOptions2D {
    fn default() -> Self {
        Self {
            dead_zone: DeadZone2D::default(),
            outer_dead_zone: 0.0,
            curve: AxisCurve::Linear,
            sensitivity: 1.0,
            invert_x: false,
            invert_y: false,
            clamp: None,
            normalize: false,
            threshold: 0.01,
        }
    }
}
impl AxisOptions2D {
    pub fn dead_zone(
        mut self,
        value: DeadZone2D,
    ) -> Self {
        self.dead_zone = value;
        validate_dead_zone_2d(self.dead_zone, self.outer_dead_zone);
        self
    }
    pub fn outer_dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        assert_dead_zone(value);
        self.outer_dead_zone = value;
        validate_dead_zone_2d(self.dead_zone, self.outer_dead_zone);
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
    pub fn invert_x(
        mut self,
        invert: bool,
    ) -> Self {
        self.invert_x = invert;
        self
    }
    pub fn invert_y(
        mut self,
        invert: bool,
    ) -> Self {
        self.invert_y = invert;
        self
    }
    pub fn clamp(
        mut self,
        clamp: AxisClamp2D,
    ) -> Self {
        self.clamp = Some(clamp);
        self
    }
    pub fn normalize(
        mut self,
        normalize: bool,
    ) -> Self {
        self.normalize = normalize;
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
        value: [f32; 2],
    ) -> [f32; 2] {
        let mut value = match self.dead_zone {
            DeadZone2D::Radial(dead_zone) => process_radial(value, dead_zone, self.outer_dead_zone, self.curve),
            DeadZone2D::PerAxis(dead_zone) => apply_vector_curve(
                [
                    process_axis_component(value[0], dead_zone, self.outer_dead_zone),
                    process_axis_component(value[1], dead_zone, self.outer_dead_zone),
                ],
                self.curve,
            ),
        };
        value[0] *= self.sensitivity;
        value[1] *= self.sensitivity;
        if self.invert_x {
            value[0] = -value[0];
        }
        if self.invert_y {
            value[1] = -value[1];
        }
        if let Some(clamp) = self.clamp {
            if let Some((start, end)) = clamp.x {
                value[0] = value[0].clamp(start, end);
            }
            if let Some((start, end)) = clamp.y {
                value[1] = value[1].clamp(start, end);
            }
        }
        if self.normalize {
            value = cap_magnitude(value, 1.0);
        }
        [value[0].clamp(-1.0, 1.0), value[1].clamp(-1.0, 1.0)]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AxisSource2D {
    Stick(GamepadStick),
    Vector { x: AxisSource1D, y: AxisSource1D },
}
impl AxisSource2D {
    pub fn stick(stick: GamepadStick) -> Self {
        Self::Stick(stick)
    }
    pub fn vector(
        x: impl Into<AxisSource1D>,
        y: impl Into<AxisSource1D>,
    ) -> Self {
        Self::Vector {
            x: x.into(),
            y: y.into(),
        }
    }
    pub fn wasd() -> Self {
        Self::vector(
            AxisSource1D::axis(key(KeyCode::D), key(KeyCode::A)),
            AxisSource1D::axis(key(KeyCode::W), key(KeyCode::S)),
        )
    }
    pub fn arrows() -> Self {
        Self::vector(
            AxisSource1D::axis(key(KeyCode::ArrowRight), key(KeyCode::ArrowLeft)),
            AxisSource1D::axis(key(KeyCode::ArrowUp), key(KeyCode::ArrowDown)),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AxisSourceState2D {
    Stick(GamepadStick),
    Vector { x: AxisSourceState1D, y: AxisSourceState1D },
}
impl AxisSourceState2D {
    pub(crate) fn value(
        &mut self,
        state: &InputState,
    ) -> [f32; 2] {
        match self {
            Self::Stick(stick) => [
                state
                    .gamepad_axis_signed_any(stick_axis_kind(*stick, Axis::X))
                    .clamp(-1.0, 1.0),
                state
                    .gamepad_axis_signed_any(stick_axis_kind(*stick, Axis::Y))
                    .clamp(-1.0, 1.0),
            ],
            Self::Vector { x, y } => [x.value(state), y.value(state)],
        }
    }
}
impl From<AxisSource2D> for AxisSourceState2D {
    fn from(value: AxisSource2D) -> Self {
        match value {
            AxisSource2D::Stick(stick) => Self::Stick(stick),
            AxisSource2D::Vector { x, y } => Self::Vector {
                x: AxisSourceState1D::from(x),
                y: AxisSourceState1D::from(y),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum AxisBindingKind2D {
    Source(AxisSource2D),
    Differentiated(Box<DeltaBinding2D>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisBinding2D {
    kind: AxisBindingKind2D,
    value: AxisOptions2D,
    options: BindingOptions,
}
impl AxisBinding2D {
    pub fn new(
        source: impl Into<AxisSource2D>,
        value: AxisOptions2D,
    ) -> Self {
        Self {
            kind: AxisBindingKind2D::Source(source.into()),
            value,
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: impl Into<AxisSource2D>,
        value: AxisOptions2D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: AxisBindingKind2D::Source(source.into()),
            value,
            options,
        }
    }
    pub fn differentiated(
        binding: DeltaBinding2D,
        value: AxisOptions2D,
    ) -> Self {
        Self::differentiated_with_options(binding, value, BindingOptions::default())
    }
    pub fn differentiated_with_options(
        binding: DeltaBinding2D,
        value: AxisOptions2D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: AxisBindingKind2D::Differentiated(Box::new(binding)),
            value,
            options,
        }
    }
    pub fn source(&self) -> &AxisSource2D {
        match &self.kind {
            AxisBindingKind2D::Source(source) => source,
            AxisBindingKind2D::Differentiated(_) => panic!("differentiated axis binding has no axis source"),
        }
    }
    pub fn value(&self) -> &AxisOptions2D {
        &self.value
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AxisBindingRuntime2D {
    kind: AxisBindingRuntimeKind2D,
    value: AxisOptions2D,
    options: BindingOptionsRuntime,
}

#[derive(Debug, Clone, PartialEq)]
enum AxisBindingRuntimeKind2D {
    Source {
        source: AxisSourceState2D,
        sampled: [f32; 2],
    },
    Differentiated(Box<DeltaBindingRuntime2D>),
}

impl From<AxisBinding2D> for AxisBindingRuntime2D {
    fn from(binding: AxisBinding2D) -> Self {
        let kind = match binding.kind {
            AxisBindingKind2D::Source(source) => AxisBindingRuntimeKind2D::Source {
                source: AxisSourceState2D::from(source),
                sampled: [0.0, 0.0],
            },
            AxisBindingKind2D::Differentiated(binding) => {
                AxisBindingRuntimeKind2D::Differentiated(Box::new(DeltaBindingRuntime2D::from(*binding)))
            },
        };
        Self {
            kind,
            value: binding.value,
            options: BindingOptionsRuntime::from(binding.options),
        }
    }
}

impl AxisBindingRuntime2D {
    pub(crate) fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.options.sample(state);
        match &mut self.kind {
            AxisBindingRuntimeKind2D::Source { source, sampled } => *sampled = source.value(state),
            AxisBindingRuntimeKind2D::Differentiated(binding) => binding.sample(state),
        }
    }
    pub(crate) fn value(&self) -> &AxisOptions2D {
        &self.value
    }
    pub(crate) fn is_differentiated(&self) -> bool {
        matches!(self.kind, AxisBindingRuntimeKind2D::Differentiated(_))
    }
    pub(crate) fn priority(&self) -> i32 {
        self.options.priority()
    }
    pub(crate) fn resolve(
        &self,
        delta: &DeltaFrame,
        dt: Duration,
    ) -> [f32; 2] {
        if !self.options.satisfied() {
            return [0.0, 0.0];
        }
        let value = match &self.kind {
            AxisBindingRuntimeKind2D::Source { sampled, .. } => *sampled,
            AxisBindingRuntimeKind2D::Differentiated(binding) => {
                if dt == Duration::ZERO {
                    return [0.0, 0.0];
                }
                let value = binding.resolve(delta, dt);
                let seconds = dt.as_secs_f32();
                [value[0] / seconds, value[1] / seconds]
            },
        };
        self.value.process(value)
    }
}

impl From<AxisSource2D> for AxisBinding2D {
    fn from(value: AxisSource2D) -> Self {
        Self::new(value, AxisOptions2D::default())
    }
}
impl From<GamepadStick> for AxisSource2D {
    fn from(value: GamepadStick) -> Self {
        Self::stick(value)
    }
}
impl From<GamepadStick> for AxisBinding2D {
    fn from(value: GamepadStick) -> Self {
        Self::from(AxisSource2D::from(value))
    }
}

fn validate_dead_zone_2d(
    dead_zone: DeadZone2D,
    outer_dead_zone: f32,
) {
    let dead_zone = match dead_zone {
        DeadZone2D::Radial(value) | DeadZone2D::PerAxis(value) => value,
    };
    validate_axis_dead_zones(dead_zone, outer_dead_zone);
}

fn validate_range(range: RangeInclusive<f32>) -> (f32, f32) {
    let start = *range.start();
    let end = *range.end();
    assert!(start.is_finite() && end.is_finite() && start <= end);
    (start, end)
}

fn process_axis_component(
    value: f32,
    dead_zone: f32,
    outer_dead_zone: f32,
) -> f32 {
    let sign = value.signum();
    let mut magnitude = value.abs().clamp(0.0, 1.0);
    if magnitude <= dead_zone {
        magnitude = 0.0;
    } else if magnitude >= 1.0 - outer_dead_zone {
        magnitude = 1.0;
    } else {
        magnitude = (magnitude - dead_zone) / (1.0 - dead_zone - outer_dead_zone);
    }
    sign * magnitude
}

fn apply_vector_curve(
    value: [f32; 2],
    curve: AxisCurve,
) -> [f32; 2] {
    scale_to_magnitude(value, curve.apply(magnitude(value)))
}

fn process_radial(
    value: [f32; 2],
    dead_zone: f32,
    outer_dead_zone: f32,
    curve: AxisCurve,
) -> [f32; 2] {
    let magnitude = magnitude(value);
    if magnitude <= dead_zone {
        return [0.0, 0.0];
    }
    let scaled = if outer_dead_zone > 0.0 && magnitude >= 1.0 - outer_dead_zone {
        1.0
    } else if magnitude <= 1.0 {
        (magnitude - dead_zone) / (1.0 - dead_zone - outer_dead_zone)
    } else {
        magnitude
    };
    scale_to_magnitude(value, curve.apply(scaled))
}

fn scale_to_magnitude(
    value: [f32; 2],
    new_magnitude: f32,
) -> [f32; 2] {
    let old_magnitude = magnitude(value);
    if old_magnitude == 0.0 {
        [0.0, 0.0]
    } else {
        let scale = new_magnitude / old_magnitude;
        [value[0] * scale, value[1] * scale]
    }
}

fn cap_magnitude(
    value: [f32; 2],
    cap: f32,
) -> [f32; 2] {
    let current = magnitude(value);
    if current > cap {
        scale_to_magnitude(value, cap)
    } else {
        value
    }
}
