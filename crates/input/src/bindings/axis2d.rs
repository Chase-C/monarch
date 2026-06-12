use std::ops::RangeInclusive;
use std::time::Duration;

use crate::bindings::curve::AxisCurve;
use crate::physical::{GamepadStick, KeyCode};
use crate::state::InputState;

use super::axis::{
    Axis, SignalValue, assert_dead_zone, remap_dead_zone_magnitude, scale_to_magnitude, stick_axis_kind,
    validate_axis_dead_zones,
};
use super::axis1d::AxisInput1D;
use super::button::key;
use super::delta::{DeltaBinding2D, DeltaBindingRuntime2D, DeltaFrame};
use super::{BindingOptions, BindingRuntimeInfo, Preconditions, SampleBinding};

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
}
impl AxisSource2D {
    pub fn stick(stick: GamepadStick) -> Self {
        Self::Stick(stick)
    }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum AxisInputKind2D {
    Source(AxisSource2D),
    Vector { x: AxisInput1D, y: AxisInput1D },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisInput2D {
    kind: AxisInputKind2D,
    value: AxisOptions2D,
}
impl AxisInput2D {
    pub fn new(source: impl Into<AxisSource2D>) -> Self {
        Self {
            kind: AxisInputKind2D::Source(source.into()),
            value: AxisOptions2D::default(),
        }
    }
    pub fn vector(
        x: impl Into<AxisInput1D>,
        y: impl Into<AxisInput1D>,
    ) -> Self {
        Self {
            kind: AxisInputKind2D::Vector {
                x: x.into(),
                y: y.into(),
            },
            value: AxisOptions2D::default(),
        }
    }
    pub fn wasd() -> Self {
        Self::vector(
            AxisInput1D::axis(key(KeyCode::D), key(KeyCode::A)),
            AxisInput1D::axis(key(KeyCode::W), key(KeyCode::S)),
        )
    }
    pub fn arrows() -> Self {
        Self::vector(
            AxisInput1D::axis(key(KeyCode::ArrowRight), key(KeyCode::ArrowLeft)),
            AxisInput1D::axis(key(KeyCode::ArrowUp), key(KeyCode::ArrowDown)),
        )
    }
    fn with_value(
        mut self,
        value: AxisOptions2D,
    ) -> Self {
        self.value = value;
        self
    }
    forward_option_setters! {
        value;
        dead_zone(value: DeadZone2D);
        outer_dead_zone(value: f32);
        curve(curve: AxisCurve);
        sensitivity(sensitivity: f32);
        invert_x(invert: bool);
        invert_y(invert: bool);
        clamp(clamp: AxisClamp2D);
        normalize() => normalize(true);
        threshold(threshold: f32);
    }
    promote_to_binding! {
        AxisBinding2D;
        when(preconditions: impl Into<Preconditions>);
        priority(priority: i32);
    }
    pub fn kind(&self) -> &AxisInputKind2D {
        &self.kind
    }
    pub fn value(&self) -> &AxisOptions2D {
        &self.value
    }
    pub(crate) fn evaluated_value(
        &mut self,
        state: &InputState,
    ) -> [f32; 2] {
        let raw = match &mut self.kind {
            AxisInputKind2D::Source(AxisSource2D::Stick(stick)) => [
                state
                    .gamepad_axis_signed_any(stick_axis_kind(*stick, Axis::X))
                    .clamp(-1.0, 1.0),
                state
                    .gamepad_axis_signed_any(stick_axis_kind(*stick, Axis::Y))
                    .clamp(-1.0, 1.0),
            ],
            AxisInputKind2D::Vector { x, y } => [x.evaluated_value(state), y.evaluated_value(state)],
        };
        self.value.process(raw)
    }
}
impl_from_widening_chain! {
    GamepadStick => AxisSource2D |value| { Self::stick(value) }
    => AxisInput2D |value| { Self::new(value) }
    => AxisBinding2D |value| {
        Self {
            kind: AxisBindingKind2D::Input(value),
            options: BindingOptions::default(),
        }
    };
}
pub fn stick(stick: GamepadStick) -> AxisInput2D {
    AxisInput2D::new(stick)
}
pub fn wasd() -> AxisInput2D {
    AxisInput2D::wasd()
}
pub fn arrows() -> AxisInput2D {
    AxisInput2D::arrows()
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
enum AxisBindingKind2D {
    Input(AxisInput2D),
    Differentiated {
        binding: Box<DeltaBinding2D>,
        value: AxisOptions2D,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisBinding2D {
    kind: AxisBindingKind2D,
    options: BindingOptions,
}
impl AxisBinding2D {
    pub fn new(
        source: impl Into<AxisInput2D>,
        value: AxisOptions2D,
    ) -> Self {
        Self {
            kind: AxisBindingKind2D::Input(source.into().with_value(value)),
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: impl Into<AxisInput2D>,
        value: AxisOptions2D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: AxisBindingKind2D::Input(source.into().with_value(value)),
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
            kind: AxisBindingKind2D::Differentiated {
                binding: Box::new(binding),
                value,
            },
            options,
        }
    }
    pub fn input(&self) -> &AxisInput2D {
        match &self.kind {
            AxisBindingKind2D::Input(input) => input,
            AxisBindingKind2D::Differentiated { .. } => panic!("differentiated axis binding has no axis input"),
        }
    }
    pub fn value(&self) -> &AxisOptions2D {
        match &self.kind {
            AxisBindingKind2D::Input(input) => input.value(),
            AxisBindingKind2D::Differentiated { value, .. } => value,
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
pub(crate) struct AxisBindingRuntime2D {
    kind: AxisRuntimeKind2D,
    options: BindingOptions,
    sampled: [f32; 2],
    satisfied: bool,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum AxisRuntimeKind2D {
    Input(AxisInput2D),
    Differentiated {
        runtime: Box<DeltaBindingRuntime2D>,
        value: AxisOptions2D,
    },
}

impl From<AxisBinding2D> for AxisBindingRuntime2D {
    fn from(binding: AxisBinding2D) -> Self {
        let kind = match binding.kind {
            AxisBindingKind2D::Input(input) => AxisRuntimeKind2D::Input(input),
            AxisBindingKind2D::Differentiated { binding, value } => AxisRuntimeKind2D::Differentiated {
                runtime: Box::new(DeltaBindingRuntime2D::from(*binding)),
                value,
            },
        };
        Self {
            kind,
            options: binding.options,
            sampled: [0.0, 0.0],
            satisfied: false,
        }
    }
}

impl SampleBinding for AxisBindingRuntime2D {
    fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.satisfied = self.options.satisfied(state);
        match &mut self.kind {
            AxisRuntimeKind2D::Input(input) => self.sampled = input.evaluated_value(state),
            AxisRuntimeKind2D::Differentiated { runtime, .. } => runtime.sample(state),
        }
    }
}

impl BindingRuntimeInfo for AxisBindingRuntime2D {
    fn priority(&self) -> i32 {
        self.options.priority_value()
    }
    fn threshold(&self) -> f32 {
        self.value().threshold_value()
    }
    fn is_differentiated(&self) -> bool {
        matches!(self.kind, AxisRuntimeKind2D::Differentiated { .. })
    }
}

impl AxisBindingRuntime2D {
    fn value(&self) -> &AxisOptions2D {
        match &self.kind {
            AxisRuntimeKind2D::Input(input) => input.value(),
            AxisRuntimeKind2D::Differentiated { value, .. } => value,
        }
    }
    pub(crate) fn resolve(
        &self,
        delta: &DeltaFrame,
        dt: Duration,
    ) -> [f32; 2] {
        if !self.satisfied {
            return [0.0, 0.0];
        }
        match &self.kind {
            AxisRuntimeKind2D::Input(_) => self.sampled,
            AxisRuntimeKind2D::Differentiated { runtime, value } => {
                if dt == Duration::ZERO {
                    return [0.0, 0.0];
                }
                let sample = runtime.resolve(delta, dt);
                let seconds = dt.as_secs_f32();
                value.process([sample[0] / seconds, sample[1] / seconds])
            },
        }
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
    let magnitude = remap_dead_zone_magnitude(value.abs(), dead_zone, outer_dead_zone);
    sign * magnitude
}

fn apply_vector_curve(
    value: [f32; 2],
    curve: AxisCurve,
) -> [f32; 2] {
    scale_to_magnitude(value, curve.apply(value.magnitude()))
}

fn process_radial(
    value: [f32; 2],
    dead_zone: f32,
    outer_dead_zone: f32,
    curve: AxisCurve,
) -> [f32; 2] {
    let magnitude = value.magnitude();
    let scaled = if outer_dead_zone > 0.0 && magnitude >= 1.0 - outer_dead_zone {
        1.0
    } else if magnitude <= 1.0 {
        remap_dead_zone_magnitude(magnitude, dead_zone, outer_dead_zone)
    } else {
        magnitude
    };
    if scaled == 0.0 {
        [0.0, 0.0]
    } else {
        scale_to_magnitude(value, curve.apply(scaled))
    }
}

fn cap_magnitude(
    value: [f32; 2],
    cap: f32,
) -> [f32; 2] {
    let current = value.magnitude();
    if current > cap {
        scale_to_magnitude(value, cap)
    } else {
        value
    }
}
