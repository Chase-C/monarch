use std::time::Duration;

use crate::action::{ActionEvent, ActionKind, ActionStorage, InputActions, Phase};
use crate::bindings::{
    AxisBindingRuntime1D, AxisBindingRuntime2D, AxisOptions1D, AxisOptions2D, ButtonBindingRuntime,
    DeltaBindingRuntime1D, DeltaBindingRuntime2D, DeltaFrame, DeltaOptions1D, DeltaOptions2D, TriggerBindingRuntime,
    TriggerOptions, magnitude,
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
    bindings: Vec<ButtonBindingRuntime>,
    events: bool,
    current: bool,
    next_current: bool,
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
            next_current: false,
            pressed: false,
            released: false,
        }
    }
}

struct TriggerActionConfig<A> {
    action: A,
    bindings: Vec<TriggerBindingRuntime>,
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
    bindings: Vec<AxisBindingRuntime1D>,
    events: bool,
    current: f32,
    previous: f32,
    current_from_differentiated: bool,
    previous_from_differentiated: bool,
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
            current_from_differentiated: false,
            previous_from_differentiated: false,
            threshold: AxisOptions1D::default().threshold_value(),
        }
    }
}

struct Axis2DActionConfig<A> {
    action: A,
    bindings: Vec<AxisBindingRuntime2D>,
    events: bool,
    current: [f32; 2],
    previous: [f32; 2],
    current_from_differentiated: bool,
    previous_from_differentiated: bool,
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
            current_from_differentiated: false,
            previous_from_differentiated: false,
            threshold: AxisOptions2D::default().threshold_value(),
        }
    }
}

struct Delta1DActionConfig<A> {
    action: A,
    bindings: Vec<DeltaBindingRuntime1D>,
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
    bindings: Vec<DeltaBindingRuntime2D>,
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

#[derive(Copy, Clone)]
struct ButtonBindingIndex {
    action: usize,
    binding: usize,
}

pub struct InputMap<A: InputActions> {
    storage: A::Storage,
    buttons: Vec<ButtonActionConfig<A>>,
    button_order: Vec<ButtonBindingIndex>,
    next_button_order: usize,
    triggers: Vec<TriggerActionConfig<A>>,
    axes1d: Vec<Axis1DActionConfig<A>>,
    axes2d: Vec<Axis2DActionConfig<A>>,
    deltas1d: Vec<Delta1DActionConfig<A>>,
    deltas2d: Vec<Delta2DActionConfig<A>>,
    delta: DeltaFrame,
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
            button_order: Vec::new(),
            next_button_order: 0,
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
            pending: Vec::new(),
            public: Vec::new(),
        };
        let mut builder = MapBuilder { map: &mut map };
        f(&mut builder);
        map.rebuild_button_order();
        map
    }
    pub fn handle(
        &mut self,
        event: &InputEvent,
        state: &InputState,
    ) {
        self.delta.accumulate(event);
        let event_delta = DeltaFrame::from_event(event);
        self.sample_continuous_bindings(state);
        self.queue_transitions(state, Some(event.timestamp), Some(&event_delta));
        self.resolve_triggers(state);
        self.resolve_axes1d(Duration::ZERO);
        self.resolve_axes2d(Duration::ZERO);
    }
    pub fn sync(
        &mut self,
        state: &InputState,
    ) {
        self.sample_continuous_bindings(state);
        self.queue_transitions(state, None, None);
        self.resolve_triggers(state);
        self.resolve_axes1d(Duration::ZERO);
        self.resolve_axes2d(Duration::ZERO);
    }
    pub fn clear_pending(&mut self) {
        self.pending.clear();
        for cfg in &mut self.buttons {
            cfg.pressed = false;
            cfg.released = false;
            for binding in &mut cfg.bindings {
                binding.clear_pending();
            }
        }
    }
    pub fn tick(
        &mut self,
        now: Duration,
        dt: Duration,
    ) {
        self.resolve_axes1d(dt);
        self.resolve_axes2d(dt);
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
            let suppress_changed = dt == Duration::ZERO && cfg.current == 0.0 && cfg.previous_from_differentiated;
            if !suppress_changed && (cfg.current - cfg.previous).abs() >= threshold && cfg.events {
                self.public
                    .push(A::Event::f32(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_f32(cfg.action, cfg.current);
            cfg.previous = cfg.current;
            cfg.previous_from_differentiated = cfg.current_from_differentiated;
        }
        for cfg in &mut self.axes2d {
            let threshold = cfg.threshold.max(f32::EPSILON);
            let delta = [cfg.current[0] - cfg.previous[0], cfg.current[1] - cfg.previous[1]];
            let suppress_changed =
                dt == Duration::ZERO && magnitude(cfg.current) == 0.0 && cfg.previous_from_differentiated;
            if !suppress_changed && magnitude(delta) >= threshold && cfg.events {
                self.public
                    .push(A::Event::vec2(cfg.action, Phase::Changed, cfg.current, now));
            }
            self.storage.set_vec2(cfg.action, cfg.current);
            cfg.previous = cfg.current;
            cfg.previous_from_differentiated = cfg.current_from_differentiated;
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

    fn rebuild_button_order(&mut self) {
        let mut order = Vec::new();
        for action in 0..self.buttons.len() {
            for binding in 0..self.buttons[action].bindings.len() {
                order.push(ButtonBindingIndex { action, binding });
            }
        }
        order.sort_by(|left, right| {
            let left_binding = &self.buttons[left.action].bindings[left.binding];
            let right_binding = &self.buttons[right.action].bindings[right.binding];
            right_binding
                .priority()
                .cmp(&left_binding.priority())
                .then_with(|| left_binding.declaration_order().cmp(&right_binding.declaration_order()))
        });
        self.button_order = order;
    }

    fn queue_transitions(
        &mut self,
        state: &InputState,
        timestamp: Option<Duration>,
        event_delta: Option<&DeltaFrame>,
    ) {
        for cfg in &mut self.buttons {
            cfg.next_current = false;
        }

        let buttons = &mut self.buttons;
        let pending = &mut self.pending;
        for index in &self.button_order {
            let cfg = &mut buttons[index.action];
            let binding = &mut cfg.bindings[index.binding];
            if binding.update_current(state) && !cfg.next_current {
                cfg.next_current = true;
                if !cfg.current {
                    cfg.current = true;
                    cfg.pressed = true;
                    if cfg.events {
                        pending.push(PendingTransition {
                            action: cfg.action,
                            phase: Phase::Activated,
                            timestamp,
                        });
                    }
                }
            }
            if let Some(delta) = event_delta {
                for _ in 0..binding.steps(state, delta) {
                    cfg.pressed = true;
                    cfg.released = true;
                    if cfg.events {
                        pending.push(PendingTransition {
                            action: cfg.action,
                            phase: Phase::Activated,
                            timestamp,
                        });
                        pending.push(PendingTransition {
                            action: cfg.action,
                            phase: Phase::Deactivated,
                            timestamp,
                        });
                    }
                }
            }
        }

        let buttons = &mut self.buttons;
        let pending = &mut self.pending;
        for index in &self.button_order {
            let cfg = &mut buttons[index.action];
            if !cfg.next_current && cfg.current {
                cfg.current = false;
                cfg.released = true;
                if cfg.events {
                    pending.push(PendingTransition {
                        action: cfg.action,
                        phase: Phase::Deactivated,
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
            let mut resolved_priority = i32::MIN;
            let mut threshold = cfg.threshold;
            for binding in &mut cfg.bindings {
                let value = binding.resolve(state);
                let value_abs = value.abs();
                let resolved_abs = resolved.abs();
                if value != 0.0
                    && (value_abs > resolved_abs
                        || (value_abs == resolved_abs && binding.priority() > resolved_priority))
                {
                    resolved = value;
                    resolved_priority = binding.priority();
                    threshold = binding.value().threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }

    fn sample_continuous_bindings(
        &mut self,
        state: &InputState,
    ) {
        for cfg in &mut self.axes1d {
            for binding in &mut cfg.bindings {
                binding.sample(state);
            }
        }
        for cfg in &mut self.axes2d {
            for binding in &mut cfg.bindings {
                binding.sample(state);
            }
        }
        for cfg in &mut self.deltas1d {
            for binding in &mut cfg.bindings {
                binding.sample(state);
            }
        }
        for cfg in &mut self.deltas2d {
            for binding in &mut cfg.bindings {
                binding.sample(state);
            }
        }
    }

    fn resolve_axes1d(
        &mut self,
        dt: Duration,
    ) {
        for cfg in &mut self.axes1d {
            let mut resolved: f32 = 0.0;
            let mut resolved_priority = i32::MIN;
            let mut threshold = cfg.threshold;
            let mut from_differentiated = false;
            for binding in &cfg.bindings {
                let value = binding.resolve(&self.delta, dt);
                let value_abs = value.abs();
                let resolved_abs = resolved.abs();
                if value != 0.0
                    && (value_abs > resolved_abs
                        || (value_abs == resolved_abs && binding.priority() > resolved_priority))
                {
                    resolved = value;
                    resolved_priority = binding.priority();
                    threshold = binding.value().threshold_value();
                    from_differentiated = binding.is_differentiated();
                }
            }
            cfg.current = resolved;
            cfg.current_from_differentiated = from_differentiated;
            if resolved != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }

    fn resolve_axes2d(
        &mut self,
        dt: Duration,
    ) {
        for cfg in &mut self.axes2d {
            let mut resolved = [0.0, 0.0];
            let mut resolved_magnitude = 0.0;
            let mut resolved_priority = i32::MIN;
            let mut threshold = cfg.threshold;
            let mut from_differentiated = false;
            for binding in &cfg.bindings {
                let value = binding.resolve(&self.delta, dt);
                let value_magnitude = magnitude(value);
                if value_magnitude != 0.0
                    && (value_magnitude > resolved_magnitude
                        || (value_magnitude == resolved_magnitude && binding.priority() > resolved_priority))
                {
                    resolved = value;
                    resolved_magnitude = value_magnitude;
                    resolved_priority = binding.priority();
                    threshold = binding.value().threshold_value();
                    from_differentiated = binding.is_differentiated();
                }
            }
            cfg.current = resolved;
            cfg.current_from_differentiated = from_differentiated;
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
            let mut resolved_priority = i32::MIN;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(&self.delta, dt);
                let value_abs = value.abs();
                let resolved_abs = resolved.abs();
                if value != 0.0
                    && (value_abs > resolved_abs
                        || (value_abs == resolved_abs && binding.priority() > resolved_priority))
                {
                    resolved = value;
                    resolved_priority = binding.priority();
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
            let mut resolved_priority = i32::MIN;
            let mut threshold = cfg.threshold;
            for binding in &cfg.bindings {
                let value = binding.resolve(&self.delta, dt);
                let value_magnitude = magnitude(value);
                if value_magnitude != 0.0
                    && (value_magnitude > resolved_magnitude
                        || (value_magnitude == resolved_magnitude && binding.priority() > resolved_priority))
                {
                    resolved = value;
                    resolved_magnitude = value_magnitude;
                    resolved_priority = binding.priority();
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
