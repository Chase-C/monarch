use std::time::Duration;

use super::axis::{Axis, magnitude};
use super::axis1d::{AxisBinding1D, AxisBindingRuntime1D};
use super::axis2d::{AxisBinding2D, AxisBindingRuntime2D};
use super::{BindingOptions, BindingOptionsRuntime};
use crate::bindings::curve::AxisCurve;
use crate::event::{InputEvent, InputEventKind};
use crate::state::InputState;

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DeltaOptions1D {
    min_filter: f32,
    curve: AxisCurve,
    sensitivity: f32,
    invert: bool,
    threshold: f32,
}
impl Default for DeltaOptions1D {
    fn default() -> Self {
        Self {
            min_filter: 0.0,
            curve: AxisCurve::Linear,
            sensitivity: 1.0,
            invert: false,
            threshold: 0.0,
        }
    }
}
impl DeltaOptions1D {
    pub fn min_filter(
        mut self,
        value: f32,
    ) -> Self {
        assert!(value.is_finite() && value >= 0.0);
        self.min_filter = value;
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
        mut value: f32,
    ) -> f32 {
        if value.abs() <= self.min_filter {
            value = 0.0;
        }
        value = self.curve.apply(value);
        value *= self.sensitivity;
        if self.invert {
            value = -value;
        }
        value
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DeltaOptions2D {
    min_filter: f32,
    curve: AxisCurve,
    sensitivity: f32,
    invert_x: bool,
    invert_y: bool,
    threshold: f32,
}
impl Default for DeltaOptions2D {
    fn default() -> Self {
        Self {
            min_filter: 0.0,
            curve: AxisCurve::Linear,
            sensitivity: 1.0,
            invert_x: false,
            invert_y: false,
            threshold: 0.0,
        }
    }
}
impl DeltaOptions2D {
    pub fn min_filter(
        mut self,
        value: f32,
    ) -> Self {
        assert!(value.is_finite() && value >= 0.0);
        self.min_filter = value;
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
        mut value: [f32; 2],
    ) -> [f32; 2] {
        if magnitude(value) <= self.min_filter {
            value = [0.0, 0.0];
        }
        value = scale_to_magnitude(value, self.curve.apply(magnitude(value)));
        value[0] *= self.sensitivity;
        value[1] *= self.sensitivity;
        if self.invert_x {
            value[0] = -value[0];
        }
        if self.invert_y {
            value[1] = -value[1];
        }
        value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeltaSource1D {
    MouseAxis(Axis),
    ScrollAxis(Axis),
    PositiveHalf(Box<DeltaSource1D>),
    NegativeHalf(Box<DeltaSource1D>),
}
impl DeltaSource1D {
    pub fn positive_half(source: DeltaSource1D) -> Self {
        Self::PositiveHalf(Box::new(source))
    }
    pub fn negative_half(source: DeltaSource1D) -> Self {
        Self::NegativeHalf(Box::new(source))
    }
    pub(crate) fn value(
        &self,
        delta: &DeltaFrame,
    ) -> f32 {
        match self {
            Self::MouseAxis(Axis::X) => delta.mouse[0],
            Self::MouseAxis(Axis::Y) => delta.mouse[1],
            Self::ScrollAxis(Axis::X) => delta.scroll[0],
            Self::ScrollAxis(Axis::Y) => delta.scroll[1],
            Self::PositiveHalf(source) => source.value(delta).max(0.0),
            Self::NegativeHalf(source) => (-source.value(delta)).max(0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeltaSource2D {
    MouseDelta,
    Scroll,
    Vector { x: DeltaSource1D, y: DeltaSource1D },
}
impl DeltaSource2D {
    pub fn vector(
        x: DeltaSource1D,
        y: DeltaSource1D,
    ) -> Self {
        Self::Vector { x, y }
    }
    pub(crate) fn value(
        &self,
        delta: &DeltaFrame,
    ) -> [f32; 2] {
        match self {
            Self::MouseDelta => delta.mouse,
            Self::Scroll => delta.scroll,
            Self::Vector { x, y } => [x.value(delta), y.value(delta)],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum DeltaBindingKind1D {
    Source(DeltaSource1D),
    Integrated(Box<AxisBinding1D>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeltaBinding1D {
    kind: DeltaBindingKind1D,
    value: DeltaOptions1D,
    options: BindingOptions,
}
impl DeltaBinding1D {
    pub fn new(
        source: DeltaSource1D,
        value: DeltaOptions1D,
    ) -> Self {
        Self {
            kind: DeltaBindingKind1D::Source(source),
            value,
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: DeltaSource1D,
        value: DeltaOptions1D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: DeltaBindingKind1D::Source(source),
            value,
            options,
        }
    }
    pub fn integrated(
        binding: AxisBinding1D,
        value: DeltaOptions1D,
    ) -> Self {
        Self::integrated_with_options(binding, value, BindingOptions::default())
    }
    pub fn integrated_with_options(
        binding: AxisBinding1D,
        value: DeltaOptions1D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: DeltaBindingKind1D::Integrated(Box::new(binding)),
            value,
            options,
        }
    }
    pub fn source(&self) -> DeltaSource1D {
        match &self.kind {
            DeltaBindingKind1D::Source(source) => source.clone(),
            DeltaBindingKind1D::Integrated(_) => panic!("integrated delta binding has no delta source"),
        }
    }
    pub fn value(&self) -> &DeltaOptions1D {
        &self.value
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
}
impl From<DeltaSource1D> for DeltaBinding1D {
    fn from(value: DeltaSource1D) -> Self {
        Self::new(value, DeltaOptions1D::default())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeltaBindingRuntime1D {
    kind: DeltaBindingRuntimeKind1D,
    value: DeltaOptions1D,
    options: BindingOptionsRuntime,
}

#[derive(Debug, Clone, PartialEq)]
enum DeltaBindingRuntimeKind1D {
    Source(DeltaSource1D),
    Integrated(Box<AxisBindingRuntime1D>),
}

impl From<DeltaBinding1D> for DeltaBindingRuntime1D {
    fn from(binding: DeltaBinding1D) -> Self {
        let kind = match binding.kind {
            DeltaBindingKind1D::Source(source) => DeltaBindingRuntimeKind1D::Source(source),
            DeltaBindingKind1D::Integrated(binding) => {
                DeltaBindingRuntimeKind1D::Integrated(Box::new(AxisBindingRuntime1D::from(*binding)))
            },
        };
        Self {
            kind,
            value: binding.value,
            options: BindingOptionsRuntime::from(binding.options),
        }
    }
}

impl DeltaBindingRuntime1D {
    pub(crate) fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.options.sample(state);
        match &mut self.kind {
            DeltaBindingRuntimeKind1D::Source(_) => {},
            DeltaBindingRuntimeKind1D::Integrated(binding) => binding.sample(state),
        }
    }
    pub(crate) fn value(&self) -> &DeltaOptions1D {
        &self.value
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
        let value = match &self.kind {
            DeltaBindingRuntimeKind1D::Source(source) => source.value(delta),
            DeltaBindingRuntimeKind1D::Integrated(binding) => {
                if dt == Duration::ZERO {
                    0.0
                } else {
                    binding.resolve(delta, dt) * dt.as_secs_f32()
                }
            },
        };
        self.value.process(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum DeltaBindingKind2D {
    Source(DeltaSource2D),
    Integrated(Box<AxisBinding2D>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeltaBinding2D {
    kind: DeltaBindingKind2D,
    value: DeltaOptions2D,
    options: BindingOptions,
}
impl DeltaBinding2D {
    pub fn new(
        source: DeltaSource2D,
        value: DeltaOptions2D,
    ) -> Self {
        Self {
            kind: DeltaBindingKind2D::Source(source),
            value,
            options: BindingOptions::default(),
        }
    }
    pub fn with_options(
        source: DeltaSource2D,
        value: DeltaOptions2D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: DeltaBindingKind2D::Source(source),
            value,
            options,
        }
    }
    pub fn integrated(
        binding: AxisBinding2D,
        value: DeltaOptions2D,
    ) -> Self {
        Self::integrated_with_options(binding, value, BindingOptions::default())
    }
    pub fn integrated_with_options(
        binding: AxisBinding2D,
        value: DeltaOptions2D,
        options: BindingOptions,
    ) -> Self {
        Self {
            kind: DeltaBindingKind2D::Integrated(Box::new(binding)),
            value,
            options,
        }
    }
    pub fn source(&self) -> DeltaSource2D {
        match &self.kind {
            DeltaBindingKind2D::Source(source) => source.clone(),
            DeltaBindingKind2D::Integrated(_) => panic!("integrated delta binding has no delta source"),
        }
    }
    pub fn value(&self) -> &DeltaOptions2D {
        &self.value
    }
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }
}
impl From<DeltaSource2D> for DeltaBinding2D {
    fn from(value: DeltaSource2D) -> Self {
        Self::new(value, DeltaOptions2D::default())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeltaBindingRuntime2D {
    kind: DeltaBindingRuntimeKind2D,
    value: DeltaOptions2D,
    options: BindingOptionsRuntime,
}

#[derive(Debug, Clone, PartialEq)]
enum DeltaBindingRuntimeKind2D {
    Source(DeltaSource2D),
    Integrated(Box<AxisBindingRuntime2D>),
}

impl From<DeltaBinding2D> for DeltaBindingRuntime2D {
    fn from(binding: DeltaBinding2D) -> Self {
        let kind = match binding.kind {
            DeltaBindingKind2D::Source(source) => DeltaBindingRuntimeKind2D::Source(source),
            DeltaBindingKind2D::Integrated(binding) => {
                DeltaBindingRuntimeKind2D::Integrated(Box::new(AxisBindingRuntime2D::from(*binding)))
            },
        };
        Self {
            kind,
            value: binding.value,
            options: BindingOptionsRuntime::from(binding.options),
        }
    }
}

impl DeltaBindingRuntime2D {
    pub(crate) fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.options.sample(state);
        match &mut self.kind {
            DeltaBindingRuntimeKind2D::Source(_) => {},
            DeltaBindingRuntimeKind2D::Integrated(binding) => binding.sample(state),
        }
    }
    pub(crate) fn value(&self) -> &DeltaOptions2D {
        &self.value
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
            DeltaBindingRuntimeKind2D::Source(source) => source.value(delta),
            DeltaBindingRuntimeKind2D::Integrated(binding) => {
                if dt == Duration::ZERO {
                    [0.0, 0.0]
                } else {
                    let seconds = dt.as_secs_f32();
                    let value = binding.resolve(delta, dt);
                    [value[0] * seconds, value[1] * seconds]
                }
            },
        };
        self.value.process(value)
    }
}

#[derive(Debug, Default, Copy, Clone, PartialEq)]
pub(crate) struct DeltaFrame {
    mouse: [f32; 2],
    scroll: [f32; 2],
}
impl DeltaFrame {
    pub(crate) fn accumulate(
        &mut self,
        event: &InputEvent,
    ) {
        match event.kind {
            InputEventKind::MouseMotion { dx, dy } => {
                self.mouse[0] += dx;
                self.mouse[1] += dy;
            },
            InputEventKind::Scroll { dx, dy } => {
                self.scroll[0] += dx;
                self.scroll[1] += dy;
            },
            _ => {},
        }
    }
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
    pub(crate) fn from_event(event: &InputEvent) -> Self {
        let mut frame = Self::default();
        frame.accumulate(event);
        frame
    }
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
