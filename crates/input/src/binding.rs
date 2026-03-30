use std::time::Duration;

use crate::source::Source;

/// Response curve for axis processing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum AxisCurve {
    /// Linear passthrough (default).
    #[default]
    Linear,
    /// Squares the value (preserving sign). Finer control at low deflections.
    Quadratic,
    /// Logarithmic response. More sensitivity at low deflections, less at high.
    Logarithmic,
}

/// Timing modifier for a binding (v0.2).
///
/// Only one timing modifier can be active per binding (mutually exclusive).
#[derive(Debug, Clone, PartialEq)]
pub enum TimingModifier {
    /// Fires after the trigger is held for at least the duration.
    Hold(Duration),
    /// Fires on release if held for less than the duration.
    Tap(Duration),
    /// Fires when the trigger is pressed twice within the duration.
    DoubleTap(Duration),
}

/// A sequential condition: the condition binding must have completed within
/// `window` before the parent binding's trigger fires.
#[derive(Debug, Clone, PartialEq)]
pub struct AfterCondition {
    pub(crate) binding: Binding,
    pub(crate) window: Duration,
}

impl AfterCondition {
    pub fn binding(&self) -> &Binding {
        &self.binding
    }

    pub fn window(&self) -> Duration {
        self.window
    }
}

/// A self-contained descriptor mapping a physical input to an action signal.
///
/// Consists of a trigger source, optional chord conditions (`.and()`),
/// optional sequential conditions (`.after()`), optional timing modifiers,
/// and optional axis/consumption modifiers. All modifiers are configured
/// via builder methods.
///
/// `Source` implements `Into<Binding>`, so bare sources can be passed
/// anywhere a `Binding` is expected.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub(crate) trigger: Source,
    pub(crate) preconditions: Vec<Source>,
    pub(crate) and_conditions: Vec<Binding>,
    pub(crate) after_conditions: Vec<AfterCondition>,

    // Timing
    pub(crate) timing: Option<TimingModifier>,
    pub(crate) strict: bool,

    // Axis processing
    pub(crate) dead_zone: Option<f32>,
    pub(crate) dead_zone_per_axis: Option<f32>,
    pub(crate) outer_dead_zone: Option<f32>,
    pub(crate) sensitivity: Option<f32>,
    pub(crate) curve: AxisCurve,
    pub(crate) invert: bool,
    pub(crate) invert_x: bool,
    pub(crate) invert_y: bool,
    pub(crate) clamp: Option<(f32, f32)>,
    pub(crate) do_normalize: bool,

    // General
    pub(crate) consumes: bool,
    pub(crate) threshold: Option<f32>,
    pub(crate) priority: Option<i32>,
}

impl Binding {
    pub fn new(source: impl Into<Source>) -> Self {
        Self {
            trigger: source.into(),
            preconditions: Vec::new(),
            and_conditions: Vec::new(),
            after_conditions: Vec::new(),
            timing: None,
            strict: false,
            dead_zone: None,
            dead_zone_per_axis: None,
            outer_dead_zone: None,
            sensitivity: None,
            curve: AxisCurve::Linear,
            invert: false,
            invert_x: false,
            invert_y: false,
            clamp: None,
            do_normalize: false,
            consumes: false,
            threshold: None,
            priority: None,
        }
    }

    // -- Conditions --

    /// Require `source` to be active when the trigger fires.
    /// Order-dependent: the precondition must be satisfied *before* the
    /// trigger activates. Checks current physical input state at evaluation
    /// time — survives context switches.
    pub fn precondition(mut self, source: impl Into<Source>) -> Self {
        self.preconditions.push(source.into());
        self
    }

    /// Require `binding` to be simultaneously active (chord).
    /// Order-independent: press order does not matter. Context-scoped —
    /// chord state resets on context switch.
    pub fn and(mut self, binding: impl Into<Binding>) -> Self {
        self.and_conditions.push(binding.into());
        self
    }

    /// Require `binding` to have completed within `window` before the
    /// trigger fires (sequential condition).
    pub fn after(mut self, binding: impl Into<Binding>, window: Duration) -> Self {
        self.after_conditions.push(AfterCondition {
            binding: binding.into(),
            window,
        });
        self
    }

    // -- Timing modifiers --

    /// Fires after the trigger is held for at least `duration`.
    /// Phases: `Started` on press → `Completed` when duration elapses →
    /// `Canceled` if released early.
    pub fn hold(mut self, duration: Duration) -> Self {
        self.timing = Some(TimingModifier::Hold(duration));
        self
    }

    /// Fires on release if held for less than `duration`.
    /// Phases: `Started` on press → `Completed` on quick release →
    /// `Canceled` if held too long.
    pub fn tap(mut self, duration: Duration) -> Self {
        self.timing = Some(TimingModifier::Tap(duration));
        self
    }

    /// Fires when pressed twice within `window`.
    /// Phases: `Started` on first press → `Completed` on second press →
    /// `Canceled` if window expires.
    pub fn double_tap(mut self, window: Duration) -> Self {
        self.timing = Some(TimingModifier::DoubleTap(window));
        self
    }

    /// Strict sequence validation for `.after()` conditions.
    /// Unrelated inputs between steps invalidate the sequence.
    pub fn strict(mut self) -> Self {
        self.strict = true;
        self
    }

    // -- Axis processing modifiers --

    /// Radial dead zone for `[f32; 2]`, or per-value for `f32`.
    /// Values below the threshold produce `0.0`; values above are
    /// smoothly remapped so the live range fills `[0, 1]`.
    pub fn dead_zone(mut self, threshold: f32) -> Self {
        self.dead_zone = Some(threshold);
        self
    }

    /// Per-axis dead zone for `[f32; 2]`. Each axis is independently remapped.
    pub fn dead_zone_per_axis(mut self, threshold: f32) -> Self {
        self.dead_zone_per_axis = Some(threshold);
        self
    }

    /// Upper remapping threshold. Values above produce `1.0`.
    /// Compensates for worn gamepad sticks.
    pub fn outer_dead_zone(mut self, threshold: f32) -> Self {
        self.outer_dead_zone = Some(threshold);
        self
    }

    /// Multiplier applied to the source value.
    pub fn sensitivity(mut self, factor: f32) -> Self {
        self.sensitivity = Some(factor);
        self
    }

    /// Response curve: `Linear`, `Quadratic`, or `Logarithmic`.
    pub fn curve(mut self, curve: AxisCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Negate the axis value. For `[f32; 2]`, negates both axes.
    pub fn invert(mut self) -> Self {
        self.invert = true;
        self
    }

    /// Negate only the X axis of an `[f32; 2]` signal.
    pub fn invert_x(mut self) -> Self {
        self.invert_x = true;
        self
    }

    /// Negate only the Y axis of an `[f32; 2]` signal.
    pub fn invert_y(mut self) -> Self {
        self.invert_y = true;
        self
    }

    /// Hard clamp to bounds (no remapping).
    pub fn clamp(mut self, min: f32, max: f32) -> Self {
        self.clamp = Some((min, max));
        self
    }

    /// Clamp `[f32; 2]` vector length to 1.0. Prevents diagonal overshoot.
    pub fn normalize(mut self) -> Self {
        self.do_normalize = true;
        self
    }

    // -- General modifiers --

    /// Consume the physical input — lower-priority contexts and subsequent
    /// bindings within the same context will not see it.
    pub fn consumes(mut self) -> Self {
        self.consumes = true;
        self
    }

    /// Minimum absolute signal change to emit an action event.
    /// Default is `0.01` for `f32`/`[f32; 2]`. Not applicable to `bool`.
    pub fn threshold(mut self, value: f32) -> Self {
        self.threshold = Some(value);
        self
    }

    /// Override specificity-based evaluation order. Higher values evaluate first.
    pub fn priority(mut self, value: i32) -> Self {
        self.priority = Some(value);
        self
    }

    // -- Getters (for settings UI) --

    pub fn source(&self) -> &Source {
        &self.trigger
    }

    pub fn preconditions(&self) -> &[Source] {
        &self.preconditions
    }

    pub fn and_conditions(&self) -> &[Binding] {
        &self.and_conditions
    }

    pub fn get_dead_zone(&self) -> Option<f32> {
        self.dead_zone
    }

    pub fn get_dead_zone_per_axis(&self) -> Option<f32> {
        self.dead_zone_per_axis
    }

    pub fn get_outer_dead_zone(&self) -> Option<f32> {
        self.outer_dead_zone
    }

    pub fn get_sensitivity(&self) -> Option<f32> {
        self.sensitivity
    }

    pub fn get_curve(&self) -> AxisCurve {
        self.curve
    }

    pub fn is_inverted(&self) -> bool {
        self.invert
    }

    pub fn is_inverted_x(&self) -> bool {
        self.invert_x
    }

    pub fn is_inverted_y(&self) -> bool {
        self.invert_y
    }

    pub fn get_clamp(&self) -> Option<(f32, f32)> {
        self.clamp
    }

    pub fn is_normalized(&self) -> bool {
        self.do_normalize
    }

    pub fn is_consuming(&self) -> bool {
        self.consumes
    }

    pub fn get_threshold(&self) -> Option<f32> {
        self.threshold
    }

    pub fn get_priority(&self) -> Option<i32> {
        self.priority
    }

    pub fn get_timing(&self) -> Option<&TimingModifier> {
        self.timing.as_ref()
    }

    pub fn after_conditions(&self) -> &[AfterCondition] {
        &self.after_conditions
    }

    pub fn is_strict(&self) -> bool {
        self.strict
    }

    /// Number of conditions. Used for specificity-based ordering.
    pub(crate) fn specificity(&self) -> usize {
        self.preconditions.len() + self.and_conditions.len() + self.after_conditions.len()
    }
}

impl<S: Into<Source>> From<S> for Binding {
    fn from(source: S) -> Self {
        Binding::new(source)
    }
}
