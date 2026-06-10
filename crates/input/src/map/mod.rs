use std::time::Duration;

use crate::action::{ActionEvent, ActionKind, ActionStorage, InputActions, Phase};
use crate::bindings::{
    AxisBindingRuntime1D, AxisBindingRuntime2D, AxisOptions1D, AxisOptions2D, ButtonBindingRuntime,
    DeltaBindingRuntime1D, DeltaBindingRuntime2D, DeltaFrame, DeltaOptions1D, DeltaOptions2D, SignalValue,
    TriggerBindingRuntime, TriggerOptions,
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

struct LevelActionConfig<A, B, V: SignalValue> {
    action: A,
    bindings: Vec<B>,
    events: bool,
    current: V,
    previous: V,
    // Always `false` for triggers, which have no differentiated bindings.
    current_from_differentiated: bool,
    previous_from_differentiated: bool,
    threshold: f32,
}
impl<A, B, V: SignalValue> LevelActionConfig<A, B, V> {
    fn new(
        action: A,
        threshold: f32,
    ) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: V::ZERO,
            previous: V::ZERO,
            current_from_differentiated: false,
            previous_from_differentiated: false,
            threshold,
        }
    }
}

struct DeltaActionConfig<A, B, V: SignalValue> {
    action: A,
    bindings: Vec<B>,
    events: bool,
    current: V,
    threshold: f32,
}
impl<A, B, V: SignalValue> DeltaActionConfig<A, B, V> {
    fn new(
        action: A,
        threshold: f32,
    ) -> Self {
        Self {
            action,
            bindings: Vec::new(),
            events: true,
            current: V::ZERO,
            threshold,
        }
    }
}

trait ActionConfig<A: InputActions> {
    type Runtime;

    fn action(&self) -> A;
    fn bindings_mut(&mut self) -> &mut Vec<Self::Runtime>;
    fn events_mut(&mut self) -> &mut bool;
}

impl<A: InputActions> ActionConfig<A> for ButtonActionConfig<A> {
    type Runtime = ButtonBindingRuntime;

    fn action(&self) -> A {
        self.action
    }
    fn bindings_mut(&mut self) -> &mut Vec<Self::Runtime> {
        &mut self.bindings
    }
    fn events_mut(&mut self) -> &mut bool {
        &mut self.events
    }
}

impl<A, B, V> ActionConfig<A> for LevelActionConfig<A, B, V>
where
    A: InputActions,
    V: SignalValue,
{
    type Runtime = B;

    fn action(&self) -> A {
        self.action
    }
    fn bindings_mut(&mut self) -> &mut Vec<Self::Runtime> {
        &mut self.bindings
    }
    fn events_mut(&mut self) -> &mut bool {
        &mut self.events
    }
}

impl<A, B, V> ActionConfig<A> for DeltaActionConfig<A, B, V>
where
    A: InputActions,
    V: SignalValue,
{
    type Runtime = B;

    fn action(&self) -> A {
        self.action
    }
    fn bindings_mut(&mut self) -> &mut Vec<Self::Runtime> {
        &mut self.bindings
    }
    fn events_mut(&mut self) -> &mut bool {
        &mut self.events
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

trait BindingRuntimeInfo {
    fn priority(&self) -> i32;
    fn threshold(&self) -> f32;
    fn is_differentiated(&self) -> bool {
        false
    }
}

impl BindingRuntimeInfo for TriggerBindingRuntime {
    fn priority(&self) -> i32 {
        TriggerBindingRuntime::priority(self)
    }
    fn threshold(&self) -> f32 {
        TriggerBindingRuntime::value(self).threshold_value()
    }
}

impl BindingRuntimeInfo for AxisBindingRuntime1D {
    fn priority(&self) -> i32 {
        AxisBindingRuntime1D::priority(self)
    }
    fn threshold(&self) -> f32 {
        AxisBindingRuntime1D::value(self).threshold_value()
    }
    fn is_differentiated(&self) -> bool {
        AxisBindingRuntime1D::is_differentiated(self)
    }
}

impl BindingRuntimeInfo for AxisBindingRuntime2D {
    fn priority(&self) -> i32 {
        AxisBindingRuntime2D::priority(self)
    }
    fn threshold(&self) -> f32 {
        AxisBindingRuntime2D::value(self).threshold_value()
    }
    fn is_differentiated(&self) -> bool {
        AxisBindingRuntime2D::is_differentiated(self)
    }
}

impl BindingRuntimeInfo for DeltaBindingRuntime1D {
    fn priority(&self) -> i32 {
        DeltaBindingRuntime1D::priority(self)
    }
    fn threshold(&self) -> f32 {
        DeltaBindingRuntime1D::value(self).threshold_value()
    }
}

impl BindingRuntimeInfo for DeltaBindingRuntime2D {
    fn priority(&self) -> i32 {
        DeltaBindingRuntime2D::priority(self)
    }
    fn threshold(&self) -> f32 {
        DeltaBindingRuntime2D::value(self).threshold_value()
    }
}

trait SampleBinding {
    fn sample(
        &mut self,
        state: &InputState,
    );
}

impl SampleBinding for AxisBindingRuntime1D {
    fn sample(
        &mut self,
        state: &InputState,
    ) {
        AxisBindingRuntime1D::sample(self, state);
    }
}

impl SampleBinding for AxisBindingRuntime2D {
    fn sample(
        &mut self,
        state: &InputState,
    ) {
        AxisBindingRuntime2D::sample(self, state);
    }
}

impl SampleBinding for DeltaBindingRuntime1D {
    fn sample(
        &mut self,
        state: &InputState,
    ) {
        DeltaBindingRuntime1D::sample(self, state);
    }
}

impl SampleBinding for DeltaBindingRuntime2D {
    fn sample(
        &mut self,
        state: &InputState,
    ) {
        DeltaBindingRuntime2D::sample(self, state);
    }
}

trait SignalOutput<A: InputActions>: SignalValue {
    fn difference(
        self,
        previous: Self,
    ) -> Self;
    fn push_changed(
        public: &mut Vec<A::Event>,
        action: A,
        value: Self,
        now: Duration,
    );
    fn set_storage(
        storage: &mut A::Storage,
        action: A,
        value: Self,
    );
}

impl<A: InputActions> SignalOutput<A> for f32 {
    fn difference(
        self,
        previous: Self,
    ) -> Self {
        self - previous
    }
    fn push_changed(
        public: &mut Vec<A::Event>,
        action: A,
        value: Self,
        now: Duration,
    ) {
        public.push(A::Event::f32(action, Phase::Changed, value, now));
    }
    fn set_storage(
        storage: &mut A::Storage,
        action: A,
        value: Self,
    ) {
        storage.set_f32(action, value);
    }
}

impl<A: InputActions> SignalOutput<A> for [f32; 2] {
    fn difference(
        self,
        previous: Self,
    ) -> Self {
        [self[0] - previous[0], self[1] - previous[1]]
    }
    fn push_changed(
        public: &mut Vec<A::Event>,
        action: A,
        value: Self,
        now: Duration,
    ) {
        public.push(A::Event::vec2(action, Phase::Changed, value, now));
    }
    fn set_storage(
        storage: &mut A::Storage,
        action: A,
        value: Self,
    ) {
        storage.set_vec2(action, value);
    }
}

pub struct InputMap<A: InputActions> {
    storage: A::Storage,
    buttons: Vec<ButtonActionConfig<A>>,
    button_order: Vec<ButtonBindingIndex>,
    triggers: Vec<LevelActionConfig<A, TriggerBindingRuntime, f32>>,
    axes1d: Vec<LevelActionConfig<A, AxisBindingRuntime1D, f32>>,
    axes2d: Vec<LevelActionConfig<A, AxisBindingRuntime2D, [f32; 2]>>,
    deltas1d: Vec<DeltaActionConfig<A, DeltaBindingRuntime1D, f32>>,
    deltas2d: Vec<DeltaActionConfig<A, DeltaBindingRuntime2D, [f32; 2]>>,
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
            triggers: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::Trigger)
                .map(|action| LevelActionConfig::new(action, TriggerOptions::default().threshold_value()))
                .collect(),
            axes1d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::AxisLevel)
                .map(|action| LevelActionConfig::new(action, AxisOptions1D::default().threshold_value()))
                .collect(),
            axes2d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::VectorLevel)
                .map(|action| LevelActionConfig::new(action, AxisOptions2D::default().threshold_value()))
                .collect(),
            deltas1d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::AxisDelta)
                .map(|action| DeltaActionConfig::new(action, DeltaOptions1D::default().threshold_value()))
                .collect(),
            deltas2d: A::variants()
                .iter()
                .copied()
                .filter(|a| a.kind() == ActionKind::VectorDelta)
                .map(|action| DeltaActionConfig::new(action, DeltaOptions2D::default().threshold_value()))
                .collect(),
            delta: DeltaFrame::default(),
            pending: Vec::new(),
            public: Vec::new(),
        };
        let mut builder = MapBuilder::new(&mut map);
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
        publish_level_configs(&mut self.triggers, &mut self.storage, &mut self.public, now, dt, false);
        publish_level_configs(&mut self.axes1d, &mut self.storage, &mut self.public, now, dt, true);
        publish_level_configs(&mut self.axes2d, &mut self.storage, &mut self.public, now, dt, true);
        publish_delta_configs(&mut self.deltas1d, &mut self.storage, &mut self.public, now);
        publish_delta_configs(&mut self.deltas2d, &mut self.storage, &mut self.public, now);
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
        resolve_level_configs(&mut self.triggers, |binding| binding.resolve(state));
    }

    fn sample_continuous_bindings(
        &mut self,
        state: &InputState,
    ) {
        sample_bindings(&mut self.axes1d, state);
        sample_bindings(&mut self.axes2d, state);
        sample_bindings(&mut self.deltas1d, state);
        sample_bindings(&mut self.deltas2d, state);
    }

    fn resolve_axes1d(
        &mut self,
        dt: Duration,
    ) {
        let delta = self.delta;
        resolve_level_configs(&mut self.axes1d, |binding| binding.resolve(&delta, dt));
    }

    fn resolve_axes2d(
        &mut self,
        dt: Duration,
    ) {
        let delta = self.delta;
        resolve_level_configs(&mut self.axes2d, |binding| binding.resolve(&delta, dt));
    }

    fn resolve_deltas1d(
        &mut self,
        dt: Duration,
    ) {
        let delta = self.delta;
        resolve_delta_configs(&mut self.deltas1d, |binding| binding.resolve(&delta, dt));
    }

    fn resolve_deltas2d(
        &mut self,
        dt: Duration,
    ) {
        let delta = self.delta;
        resolve_delta_configs(&mut self.deltas2d, |binding| binding.resolve(&delta, dt));
    }
}

struct Arbitration<V: SignalValue> {
    value: V,
    threshold: f32,
    from_differentiated: bool,
    found: bool,
}

fn arbitrate_bindings<B, V, F>(
    bindings: &mut [B],
    current_threshold: f32,
    mut resolve: F,
) -> Arbitration<V>
where
    B: BindingRuntimeInfo,
    V: SignalValue,
    F: FnMut(&mut B) -> V,
{
    let mut value = V::ZERO;
    let mut magnitude = 0.0;
    let mut priority = i32::MIN;
    let mut threshold = current_threshold;
    let mut from_differentiated = false;
    let mut found = false;

    for binding in bindings {
        let candidate = resolve(binding);
        let candidate_magnitude = candidate.magnitude();
        let candidate_priority = binding.priority();
        if candidate_magnitude != 0.0
            && (candidate_magnitude > magnitude || (candidate_magnitude == magnitude && candidate_priority > priority))
        {
            value = candidate;
            magnitude = candidate_magnitude;
            priority = candidate_priority;
            threshold = binding.threshold();
            from_differentiated = binding.is_differentiated();
            found = true;
        }
    }

    Arbitration {
        value,
        threshold,
        from_differentiated,
        found,
    }
}

fn resolve_level_configs<A, B, V, F>(
    configs: &mut [LevelActionConfig<A, B, V>],
    mut resolve: F,
) where
    B: BindingRuntimeInfo,
    V: SignalValue,
    F: FnMut(&mut B) -> V,
{
    for cfg in configs {
        let resolved = arbitrate_bindings(&mut cfg.bindings, cfg.threshold, &mut resolve);
        cfg.current = resolved.value;
        cfg.current_from_differentiated = resolved.from_differentiated;
        if resolved.found {
            cfg.threshold = resolved.threshold;
        }
    }
}

fn resolve_delta_configs<A, B, V, F>(
    configs: &mut [DeltaActionConfig<A, B, V>],
    mut resolve: F,
) where
    B: BindingRuntimeInfo,
    V: SignalValue,
    F: FnMut(&mut B) -> V,
{
    for cfg in configs {
        let resolved = arbitrate_bindings(&mut cfg.bindings, cfg.threshold, &mut resolve);
        cfg.current = resolved.value;
        if resolved.found {
            cfg.threshold = resolved.threshold;
        }
    }
}

fn sample_bindings<A, C>(
    configs: &mut [C],
    state: &InputState,
) where
    A: InputActions,
    C: ActionConfig<A>,
    C::Runtime: SampleBinding,
{
    for cfg in configs {
        for binding in cfg.bindings_mut() {
            binding.sample(state);
        }
    }
}

fn publish_level_configs<A, B, V>(
    configs: &mut [LevelActionConfig<A, B, V>],
    storage: &mut A::Storage,
    public: &mut Vec<A::Event>,
    now: Duration,
    dt: Duration,
    suppress_differentiated_zero: bool,
) where
    A: InputActions,
    V: SignalOutput<A>,
{
    for cfg in configs {
        let threshold = cfg.threshold.max(f32::EPSILON);
        let suppress_changed = suppress_differentiated_zero
            && dt == Duration::ZERO
            && cfg.current.magnitude() == 0.0
            && cfg.previous_from_differentiated;
        if !suppress_changed && cfg.current.difference(cfg.previous).magnitude() >= threshold && cfg.events {
            V::push_changed(public, cfg.action, cfg.current, now);
        }
        V::set_storage(storage, cfg.action, cfg.current);
        cfg.previous = cfg.current;
        cfg.previous_from_differentiated = cfg.current_from_differentiated;
    }
}

fn publish_delta_configs<A, B, V>(
    configs: &mut [DeltaActionConfig<A, B, V>],
    storage: &mut A::Storage,
    public: &mut Vec<A::Event>,
    now: Duration,
) where
    A: InputActions,
    V: SignalOutput<A>,
{
    for cfg in configs {
        if cfg.current.magnitude() > cfg.threshold && cfg.events {
            V::push_changed(public, cfg.action, cfg.current, now);
        }
        V::set_storage(storage, cfg.action, cfg.current);
    }
}

fn same_action<A: InputActions>(
    left: A,
    right: A,
) -> bool {
    std::mem::discriminant(&left) == std::mem::discriminant(&right)
}
