use std::time::Duration;

use crate::action::{ActionEvent, ActionKind, ActionStorage, InputActions, Phase};
use crate::bindings::{
    AxisBinding1D, AxisBinding2D, AxisOptions1D, AxisOptions2D, ButtonBinding, ButtonPattern, DeltaBinding1D,
    DeltaBinding2D, DeltaFrame, DeltaOptions1D, DeltaOptions2D, TriggerBinding, TriggerOptions, magnitude,
};
use crate::event::InputEvent;
use crate::state::InputState;

mod builder;

pub use builder::{
    Axis1DActionBuilder, Axis2DActionBuilder, ButtonActionBuilder, Delta1DActionBuilder, Delta2DActionBuilder,
    MapBuilder, TriggerActionBuilder,
};

struct ButtonActionConfig<A> {
    action: A,
    bindings: Vec<ButtonBinding>,
    events: bool,
    current: bool,
    pressed: bool,
    released: bool,
}
impl<A> ButtonActionConfig<A> {
    fn new(action: A) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: false,
            pressed: false,
            released: false,
        }
    }
}

struct TriggerActionConfig<A> {
    action: A,
    bindings: Vec<TriggerBinding>,
    events: bool,
    current: f32,
    previous: f32,
    threshold: f32,
}
impl<A> TriggerActionConfig<A> {
    fn new(action: A) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: 0.0,
            previous: 0.0,
            threshold: TriggerOptions::default().threshold_value(),
        }
    }
}

struct Axis1DActionConfig<A> {
    action: A,
    bindings: Vec<AxisBinding1D>,
    events: bool,
    current: f32,
    previous: f32,
    threshold: f32,
}
impl<A> Axis1DActionConfig<A> {
    fn new(action: A) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: 0.0,
            previous: 0.0,
            threshold: AxisOptions1D::default().threshold_value(),
        }
    }
}

struct Axis2DActionConfig<A> {
    action: A,
    bindings: Vec<AxisBinding2D>,
    events: bool,
    current: [f32; 2],
    previous: [f32; 2],
    threshold: f32,
}
impl<A> Axis2DActionConfig<A> {
    fn new(action: A) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: [0.0, 0.0],
            previous: [0.0, 0.0],
            threshold: AxisOptions2D::default().threshold_value(),
        }
    }
}

struct Delta1DActionConfig<A> {
    action: A,
    bindings: Vec<DeltaBinding1D>,
    events: bool,
    current: f32,
    threshold: f32,
}
impl<A> Delta1DActionConfig<A> {
    fn new(action: A) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: 0.0,
            threshold: DeltaOptions1D::default().threshold_value(),
        }
    }
}

struct Delta2DActionConfig<A> {
    action: A,
    bindings: Vec<DeltaBinding2D>,
    events: bool,
    current: [f32; 2],
    threshold: f32,
}
impl<A> Delta2DActionConfig<A> {
    fn new(action: A) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: [0.0, 0.0],
            threshold: DeltaOptions2D::default().threshold_value(),
        }
    }
}

struct PendingTransition<A> {
    action: A,
    phase: Phase,
    timestamp: Option<Duration>,
}

pub struct InputMap<A: InputActions> {
    storage: A::Storage,
    buttons: Vec<ButtonActionConfig<A>>,
    triggers: Vec<TriggerActionConfig<A>>,
    axes1d: Vec<Axis1DActionConfig<A>>,
    axes2d: Vec<Axis2DActionConfig<A>>,
    deltas1d: Vec<Delta1DActionConfig<A>>,
    deltas2d: Vec<Delta2DActionConfig<A>>,
    delta: DeltaFrame,
    state: InputState,
    pending: Vec<PendingTransition<A>>,
    public: Vec<A::Event>,
}
impl<A: InputActions> InputMap<A> {
    pub fn new<F>(f: F) -> Self
    where
        F: FnOnce(&mut MapBuilder<'_, A>),
    {
        let mut map = Self {
            storage: A::Storage::default(),
            buttons: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::Discrete)
                .map(ButtonActionConfig::new)
                .collect(),
            triggers: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::Trigger)
                .map(TriggerActionConfig::new)
                .collect(),
            axes1d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::AxisLevel)
                .map(Axis1DActionConfig::new)
                .collect(),
            axes2d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::VectorLevel)
                .map(Axis2DActionConfig::new)
                .collect(),
            deltas1d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::AxisDelta)
                .map(Delta1DActionConfig::new)
                .collect(),
            deltas2d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::VectorDelta)
                .map(Delta2DActionConfig::new)
                .collect(),
            delta: DeltaFrame::default(),
            state: InputState::default(),
            pending: Vec::new(),
            public: Vec::new(),
        };
        let mut builder = MapBuilder { map: &mut map };
        f(&mut builder);
        map
    }
    pub fn handle(
        &mut self,
        event: &InputEvent,
        state: &InputState,
    ) {
        self.delta.accumulate(event);
        self.state = state.clone();
        self.queue_transitions(state, Some(event.timestamp));
        self.resolve_triggers(state);
        self.resolve_axes1d(state, Duration::ZERO);
        self.resolve_axes2d(state, Duration::ZERO);
    }
    pub fn sync(
        &mut self,
        state: &InputState,
    ) {
        self.state = state.clone();
        self.queue_transitions(state, None);
        self.resolve_triggers(state);
        self.resolve_axes1d(state, Duration::ZERO);
        self.resolve_axes2d(state, Duration::ZERO);
    }
    pub fn clear_pending(&mut self) {
        self.pending.clear();
        for cfg in &mut self.buttons {
            cfg.pressed = false;
            cfg.released = false;
        }
    }
    pub fn tick(
        &mut self,
        now: Duration,
        dt: Duration,
    ) {
        let state = self.state.clone();
        self.resolve_axes1d(&state, dt);
        self.resolve_axes2d(&state, dt);
        self.resolve_deltas1d(dt);
        self.resolve_deltas2d(dt);
        self.public.clear();
        self.public.extend(
            self.pending
                .drain(..)
                .map(|pending| A::Event::discrete(pending.action, pending.phase, pending.timestamp.unwrap_or(now))),
        );
        for cfg in &mut self.triggers {
            let threshold = cfg.threshold.max(f32::EPSILON);
            if (cfg.current - cfg.previous).abs() >= threshold && cfg.events {
                self.public
                    .push(A::Event::f32(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_f32(cfg.action, cfg.current);
            cfg.previous = cfg.current;
        }
        for cfg in &mut self.axes1d {
            let threshold = cfg.threshold.max(f32::EPSILON);
            let suppress_changed = dt == Duration::ZERO && cfg.bindings.iter().any(AxisBinding1D::is_differentiated);
            if !suppress_changed && (cfg.current - cfg.previous).abs() >= threshold && cfg.events {
                self.public
                    .push(A::Event::f32(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_f32(cfg.action, cfg.current);
            cfg.previous = cfg.current;
        }
        for cfg in &mut self.axes2d {
            let threshold = cfg.threshold.max(f32::EPSILON);
            let delta = [cfg.current[0] - cfg.previous[0], cfg.current[1] - cfg.previous[1]];
            let suppress_changed = dt == Duration::ZERO && cfg.bindings.iter().any(AxisBinding2D::is_differentiated);
            if !suppress_changed && magnitude(delta) >= threshold && cfg.events {
                self.public
                    .push(A::Event::vec2(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_vec2(cfg.action, cfg.current);
            cfg.previous = cfg.current;
        }
        for cfg in &mut self.deltas1d {
            if cfg.current.abs() > cfg.threshold && cfg.events {
                self.public
                    .push(A::Event::f32(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_f32(cfg.action, cfg.current);
        }
        for cfg in &mut self.deltas2d {
            if magnitude(cfg.current) > cfg.threshold && cfg.events {
                self.public
                    .push(A::Event::vec2(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_vec2(cfg.action, cfg.current);
        }
        self.delta.reset();
        for cfg in &mut self.buttons {
            self.storage
                .set_discrete(cfg.action, cfg.current, cfg.pressed, cfg.released);
            cfg.pressed = false;
            cfg.released = false;
        }
    }
    pub fn events(&self) -> impl Iterator<Item = &A::Event> {
        self.public.iter()
    }
    pub fn storage(&self) -> &A::Storage {
        &self.storage
    }

    fn queue_transitions(
        &mut self,
        state: &InputState,
        timestamp: Option<Duration>,
    ) {
        for cfg in &mut self.buttons {
            let current = cfg.bindings.iter().any(|b| match b.pattern {
                ButtonPattern::Press(source) => source.pressed(state),
            });
            if current != cfg.current {
                cfg.current = current;
                let phase = if current {
                    cfg.pressed = true;
                    Phase::Activated
                } else {
                    cfg.released = true;
                    Phase::Deactivated
                };
                if cfg.events {
                    self.pending.push(PendingTransition {
                        action: cfg.action,
                        phase,
                        timestamp,
                    });
                }
            }
        }
    }

    fn resolve_triggers(
        &mut self,
        state: &InputState,
    ) {
        for cfg in &mut self.triggers {
            let mut resolved: f32 = 0.0;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(state);
                if value != 0.0 && value.abs() > resolved.abs() {
                    resolved = value;
                    threshold = binding.value().threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }

    fn resolve_axes1d(
        &mut self,
        state: &InputState,
        dt: Duration,
    ) {
        for cfg in &mut self.axes1d {
            let mut resolved: f32 = 0.0;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(state, &self.delta, dt);
                if value != 0.0 && value.abs() > resolved.abs() {
                    resolved = value;
                    threshold = binding.value().threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }

    fn resolve_axes2d(
        &mut self,
        state: &InputState,
        dt: Duration,
    ) {
        for cfg in &mut self.axes2d {
            let mut resolved = [0.0, 0.0];
            let mut resolved_magnitude = 0.0;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(state, &self.delta, dt);
                let value_magnitude = magnitude(value);
                if value_magnitude != 0.0 && value_magnitude > resolved_magnitude {
                    resolved = value;
                    resolved_magnitude = value_magnitude;
                    threshold = binding.value().threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved_magnitude != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }

    fn resolve_deltas1d(
        &mut self,
        dt: Duration,
    ) {
        for cfg in &mut self.deltas1d {
            let mut resolved: f32 = 0.0;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(&self.delta, &self.state, dt);
                if value != 0.0 && value.abs() > resolved.abs() {
                    resolved = value;
                    threshold = binding.value().threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }

    fn resolve_deltas2d(
        &mut self,
        dt: Duration,
    ) {
        for cfg in &mut self.deltas2d {
            let mut resolved = [0.0, 0.0];
            let mut resolved_magnitude = 0.0;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(&self.delta, &self.state, dt);
                let value_magnitude = magnitude(value);
                if value_magnitude != 0.0 && value_magnitude > resolved_magnitude {
                    resolved = value;
                    resolved_magnitude = value_magnitude;
                    threshold = binding.value().threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved_magnitude != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }
}

fn same_action<A: InputActions>(
    left: A,
    right: A,
) -> bool {
    std::mem::discriminant(&left) == std::mem::discriminant(&right)
}
