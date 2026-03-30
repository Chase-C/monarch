use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::action::{InputActions, Phase, RawSignal, SignalKind, StorageOps};
use crate::binding::Binding;
use crate::context::ContextId;
use crate::error::BindingConflict;
use crate::gamepad::{GamepadAxisKind, GamepadButton, GamepadId, GamepadStick};
use crate::input_event::{InputEvent, InputEventKind};
use crate::key_code::KeyCode;
use crate::listen::{ListenFilter, ListenState};
use crate::machine::{source_active, BindingMachine};
use crate::mouse::MouseButton;
use crate::source::{Axis, Source};
use crate::axis;

// ---------------------------------------------------------------------------
// InputState — raw physical input tracking
// ---------------------------------------------------------------------------

#[derive(Default)]
pub(crate) struct InputState {
    pub held_keys: HashSet<KeyCode>,
    pub held_mouse_buttons: HashSet<MouseButton>,
    pub held_gamepad_buttons: HashMap<GamepadId, HashSet<GamepadButton>>,
    pub gamepad_axes: HashMap<GamepadAxisKind, f32>,
    pub mouse_delta: [f64; 2],
    pub scroll_delta: [f64; 2],
}

// ---------------------------------------------------------------------------
// Context / binding registration internals
// ---------------------------------------------------------------------------

struct ContextData<A: InputActions> {
    bindings: HashMap<A, Vec<BindingMachine>>,
    events_disabled: HashSet<A>,
}

impl<A: InputActions> Default for ContextData<A> {
    fn default() -> Self {
        Self {
            bindings: HashMap::new(),
            events_disabled: HashSet::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// ConsumedSource — tracks which physical sources have been consumed
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum ConsumedSource {
    Key(KeyCode),
    MouseButton(MouseButton),
    MouseDelta,
    Scroll,
    GamepadButton(GamepadButton),
    GamepadAxis(GamepadAxisKind),
    GamepadStick(GamepadStick),
    CompositeKeyComponent(KeyCode),
}

fn insert_consumed_keys(source: &Source, consumed: &mut HashSet<ConsumedSource>) {
    match source {
        Source::Key(code) => { consumed.insert(ConsumedSource::Key(*code)); }
        Source::MouseButton(btn) => { consumed.insert(ConsumedSource::MouseButton(*btn)); }
        Source::MouseDelta | Source::MouseAxis(_) => { consumed.insert(ConsumedSource::MouseDelta); }
        Source::Scroll | Source::ScrollAxis(_) => { consumed.insert(ConsumedSource::Scroll); }
        Source::GamepadButton(btn) => { consumed.insert(ConsumedSource::GamepadButton(*btn)); }
        Source::GamepadAxis(axis) => { consumed.insert(ConsumedSource::GamepadAxis(*axis)); }
        Source::GamepadStick(stick) => { consumed.insert(ConsumedSource::GamepadStick(*stick)); }
        Source::CompositeKeys(map) => {
            for (k, _, _) in &map.mappings {
                consumed.insert(ConsumedSource::CompositeKeyComponent(*k));
            }
        }
    }
}

fn is_consumed(source: &Source, consumed: &HashSet<ConsumedSource>) -> bool {
    match source {
        Source::Key(code) => {
            consumed.contains(&ConsumedSource::Key(*code))
                || consumed.contains(&ConsumedSource::CompositeKeyComponent(*code))
        }
        Source::MouseButton(btn) => consumed.contains(&ConsumedSource::MouseButton(*btn)),
        Source::MouseDelta | Source::MouseAxis(_) => {
            consumed.contains(&ConsumedSource::MouseDelta)
        }
        Source::Scroll | Source::ScrollAxis(_) => consumed.contains(&ConsumedSource::Scroll),
        Source::GamepadButton(btn) => consumed.contains(&ConsumedSource::GamepadButton(*btn)),
        Source::GamepadAxis(axis) => consumed.contains(&ConsumedSource::GamepadAxis(*axis)),
        Source::GamepadStick(stick) => consumed.contains(&ConsumedSource::GamepadStick(*stick)),
        Source::CompositeKeys(map) => map.mappings.iter().any(|(k, _, _)| {
            consumed.contains(&ConsumedSource::Key(*k))
                || consumed.contains(&ConsumedSource::CompositeKeyComponent(*k))
        }),
    }
}

// ---------------------------------------------------------------------------
// Winner info for resolve_bindings
// ---------------------------------------------------------------------------

/// Winner info tracked during resolve_bindings.
struct WinnerInfo {
    signal: RawSignal,
    timestamp: Duration,
    threshold: Option<f32>,
    phases: smallvec::SmallVec<[Phase; 2]>,
    has_timing: bool,
    context: ContextId,
}

// ---------------------------------------------------------------------------
// Builder types for initialization API
// ---------------------------------------------------------------------------

/// Top-level binding setup, accessed via `InputMap::new()` closure.
pub struct BindingSetup<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
}

impl<'a, A: InputActions> BindingSetup<'a, A> {
    /// Define bindings for a context.
    pub fn context(&mut self, id: ContextId, setup: impl FnOnce(&mut ContextSetup<'_, A>)) {
        let data = self.map.contexts.entry(id).or_default();
        let mut ctx_setup = ContextSetup {
            data,
            next_order: &mut self.map.next_declaration_order,
        };
        setup(&mut ctx_setup);
    }
}

/// Context-level binding setup.
pub struct ContextSetup<'a, A: InputActions> {
    data: &'a mut ContextData<A>,
    next_order: &'a mut usize,
}

impl<'a, A: InputActions> ContextSetup<'a, A> {
    /// Begin configuring bindings for an action.
    pub fn action(&mut self, action: A) -> ActionBuilder<'_, A> {
        ActionBuilder {
            data: self.data,
            action,
            next_order: self.next_order,
        }
    }
}

/// Builder for configuring bindings on a single action within a context.
pub struct ActionBuilder<'a, A: InputActions> {
    data: &'a mut ContextData<A>,
    action: A,
    next_order: &'a mut usize,
}

impl<'a, A: InputActions> ActionBuilder<'a, A> {
    /// Add a binding for this action.
    pub fn bind(&mut self, binding: impl Into<Binding>) -> &mut Self {
        let order = *self.next_order;
        *self.next_order += 1;
        self.data
            .bindings
            .entry(self.action)
            .or_default()
            .push(BindingMachine::from_binding(binding.into(), order));
        self
    }

    /// Disable event emission for this action in this context.
    pub fn events(&mut self, enabled: bool) -> &mut Self {
        if enabled {
            self.data.events_disabled.remove(&self.action);
        } else {
            self.data.events_disabled.insert(self.action);
        }
        self
    }
}

// ---------------------------------------------------------------------------
// InputMap<A>
// ---------------------------------------------------------------------------

/// The central input mapping system.
///
/// Generic over `A: InputActions` — the user's derive-macro'd action enum.
/// Translates raw physical input into typed action signals and events.
pub struct InputMap<A: InputActions> {
    storage: A::Storage,
    events: Vec<A::Event>,

    contexts: HashMap<ContextId, ContextData<A>>,
    active_contexts: Vec<ContextId>,
    pending_active: Option<Vec<ContextId>>,

    input_state: InputState,
    last_event_timestamp: Duration,

    listen_state: Option<ListenState>,
    next_declaration_order: usize,

    hold_progress_cache: HashMap<usize, f32>,
}

impl<A: InputActions> InputMap<A> {
    /// Create a new `InputMap` with default bindings defined in the setup closure.
    pub fn new(setup: impl FnOnce(&mut BindingSetup<'_, A>)) -> Self {
        let mut map = Self {
            storage: A::Storage::default(),
            events: Vec::new(),
            contexts: HashMap::new(),
            active_contexts: Vec::new(),
            pending_active: None,
            input_state: InputState::default(),
            last_event_timestamp: Duration::ZERO,
            listen_state: None,
            next_declaration_order: 0,
            hold_progress_cache: HashMap::new(),
        };

        let mut binding_setup = BindingSetup { map: &mut map };
        setup(&mut binding_setup);

        map
    }

    // -- Context management --

    /// Set the active contexts. Takes effect at the next `end_frame()`.
    /// Index 0 = highest priority.
    pub fn set_active(&mut self, contexts: &[ContextId]) {
        self.pending_active = Some(contexts.to_vec());
    }

    // -- Event ingestion --

    /// Feed a physical input event (translated via `InputSource`).
    pub fn handle(&mut self, event: InputEvent) {
        // Listening mode: capture and return
        if let Some(ref mut listen) = self.listen_state {
            if listen.try_capture(&event) {
                self.update_input_state(&event);
                self.last_event_timestamp = event.timestamp;
                return;
            }
        }

        self.update_input_state(&event);
        self.last_event_timestamp = event.timestamp;

        // Only advance machines in active contexts. Preconditions handle
        // cross-context state (they query InputState directly), while chord
        // and timing state is scoped to the context lifecycle.
        for ctx_id in &self.active_contexts {
            if let Some(ctx) = self.contexts.get_mut(ctx_id) {
                for machines in ctx.bindings.values_mut() {
                    for machine in machines.iter_mut() {
                        machine.advance(&event, &self.input_state);
                    }
                }
            }
        }
    }

    /// Resolve all active bindings and emit action events.
    /// Called once per frame after all input events are fed.
    ///
    /// `now` is the current frame time as a `Duration` since the same epoch
    /// used for `InputEvent` timestamps.
    pub fn end_frame(&mut self, now: Duration) {
        // Apply pending context switch
        if let Some(active) = self.pending_active.take() {
            // Reset machines in newly activated contexts so no stale
            // timing/chord state carries over from a prior activation.
            for ctx_id in &active {
                if !self.active_contexts.contains(ctx_id) {
                    if let Some(ctx_data) = self.contexts.get_mut(ctx_id) {
                        for machines in ctx_data.bindings.values_mut() {
                            for machine in machines.iter_mut() {
                                machine.reset();
                            }
                        }
                    }
                }
            }
            self.active_contexts = active;
        }

        // Clear previous frame's events
        self.events.clear();

        // If listening mode, skip evaluation
        if self.listen_state.is_some() {
            self.reset_accumulators();
            return;
        }

        // Tick machines and resolve
        self.resolve_bindings(now);

        // Reset per-frame accumulators
        self.reset_accumulators();
    }

    // -- Polling --

    /// Access the current frame's action events.
    pub fn events(&self) -> &[A::Event] {
        &self.events
    }

    /// Access the typed storage. Used by the generated accessor trait.
    #[doc(hidden)]
    pub fn storage(&self) -> &A::Storage {
        &self.storage
    }

    /// Returns the hold progress for an action. Used by the generated accessor trait.
    /// Returns `0.0` if not held or if the action has no `.hold()` binding.
    #[doc(hidden)]
    pub fn hold_progress_for(&self, action: A) -> f32 {
        self.hold_progress_cache
            .get(&action.index())
            .copied()
            .unwrap_or(0.0)
    }

    // -- Runtime rebinding --

    /// Add a binding for an action in a context.
    pub fn bind(&mut self, context: ContextId, action: A, binding: impl Into<Binding>) {
        let order = self.next_declaration_order;
        self.next_declaration_order += 1;
        self.contexts
            .entry(context)
            .or_default()
            .bindings
            .entry(action)
            .or_default()
            .push(BindingMachine::from_binding(binding.into(), order));
    }

    /// Remove all bindings for an action in a context.
    pub fn clear_bindings(&mut self, context: ContextId, action: A) {
        if let Some(ctx) = self.contexts.get_mut(&context) {
            ctx.bindings.remove(&action);
        }
    }

    /// Get the current bindings for an action in a context.
    pub fn bindings(&self, context: ContextId, action: A) -> Vec<&Binding> {
        self.contexts
            .get(&context)
            .and_then(|ctx| ctx.bindings.get(&action))
            .map(|machines| machines.iter().map(|m| &m.binding).collect())
            .unwrap_or_default()
    }

    /// Replace all bindings for an action in a context.
    pub fn set_bindings(&mut self, context: ContextId, action: A, bindings: Vec<Binding>) {
        let ctx = self.contexts.entry(context).or_default();
        let machines: Vec<BindingMachine> = bindings
            .into_iter()
            .map(|binding| {
                let order = self.next_declaration_order;
                self.next_declaration_order += 1;
                BindingMachine::from_binding(binding, order)
            })
            .collect();
        ctx.bindings.insert(action, machines);
    }

    /// Set whether events are emitted for an action in a context.
    pub fn set_events(&mut self, context: ContextId, action: A, enabled: bool) {
        let ctx = self.contexts.entry(context).or_default();
        if enabled {
            ctx.events_disabled.remove(&action);
        } else {
            ctx.events_disabled.insert(action);
        }
    }

    /// Detect binding conflicts in a context.
    /// Returns pairs of actions whose trigger sources overlap.
    pub fn conflicts(&self, context: ContextId) -> Vec<BindingConflict<A>> {
        let mut conflicts = Vec::new();
        let Some(ctx) = self.contexts.get(&context) else {
            return conflicts;
        };

        let actions: Vec<A> = ctx.bindings.keys().copied().collect();
        for i in 0..actions.len() {
            for j in (i + 1)..actions.len() {
                let a = actions[i];
                let b = actions[j];
                let machines_a = &ctx.bindings[&a];
                let machines_b = &ctx.bindings[&b];

                for ma in machines_a {
                    for mb in machines_b {
                        if sources_overlap(&ma.binding.trigger, &mb.binding.trigger) {
                            conflicts.push(BindingConflict {
                                action_a: a,
                                action_b: b,
                                source: ma.binding.trigger.clone(),
                            });
                        }
                    }
                }
            }
        }

        conflicts
    }

    // -- Listening mode --

    /// Enter listening mode. `handle()` captures the next physical input
    /// instead of evaluating bindings.
    pub fn start_listening(&mut self, filter: ListenFilter) {
        self.listen_state = Some(ListenState::new(filter));
    }

    /// Returns the captured source if available. Clears listening mode on success.
    pub fn poll_listen(&mut self) -> Option<Source> {
        let captured = self.listen_state.as_ref()?.captured.clone()?;
        self.listen_state = None;
        Some(captured)
    }

    /// Cancel listening mode without capturing.
    pub fn stop_listening(&mut self) {
        self.listen_state = None;
    }

    // -- Internal helpers --

    fn update_input_state(&mut self, event: &InputEvent) {
        match &event.kind {
            InputEventKind::Key { code, pressed } => {
                if *pressed {
                    self.input_state.held_keys.insert(*code);
                } else {
                    self.input_state.held_keys.remove(code);
                }
            }
            InputEventKind::MouseButton { button, pressed } => {
                if *pressed {
                    self.input_state.held_mouse_buttons.insert(*button);
                } else {
                    self.input_state.held_mouse_buttons.remove(button);
                }
            }
            InputEventKind::MouseMotion { dx, dy } => {
                self.input_state.mouse_delta[0] += dx;
                self.input_state.mouse_delta[1] += dy;
            }
            InputEventKind::Scroll { dx, dy } => {
                self.input_state.scroll_delta[0] += dx;
                self.input_state.scroll_delta[1] += dy;
            }
            InputEventKind::GamepadButton {
                gamepad,
                button,
                pressed,
            } => {
                let buttons = self
                    .input_state
                    .held_gamepad_buttons
                    .entry(*gamepad)
                    .or_default();
                if *pressed {
                    buttons.insert(*button);
                } else {
                    buttons.remove(button);
                }
            }
            InputEventKind::GamepadAxis { axis, value, .. } => {
                self.input_state.gamepad_axes.insert(*axis, *value);
            }
            InputEventKind::GamepadConnected { .. }
            | InputEventKind::GamepadDisconnected { .. }
            | InputEventKind::Tick => {}
        }
    }

    fn reset_accumulators(&mut self) {
        self.input_state.mouse_delta = [0.0, 0.0];
        self.input_state.scroll_delta = [0.0, 0.0];
    }

    fn resolve_bindings(&mut self, now: Duration) {
        let mut consumed: HashSet<ConsumedSource> = HashSet::new();
        let mut winners: HashMap<usize, WinnerInfo> = HashMap::new();

        self.hold_progress_cache.clear();

        let active_contexts = self.active_contexts.clone();

        // Synthetic tick event drives time-based transitions (hold timers,
        // timeouts, state-driven sources, pulse expiry) in active contexts.
        let tick_event = InputEvent {
            kind: InputEventKind::Tick,
            timestamp: now,
        };
        for ctx_id in &active_contexts {
            if let Some(ctx_data) = self.contexts.get_mut(ctx_id) {
                for machines in ctx_data.bindings.values_mut() {
                    for machine in machines.iter_mut() {
                        machine.advance(&tick_event, &self.input_state);
                    }
                }
            }
        }

        // Phase 1: Evaluate and arbitrate per context.
        for ctx_id in &active_contexts {
            let Some(ctx_data) = self.contexts.get_mut(ctx_id) else {
                continue;
            };

            // Compute hold progress
            for (&action, machines) in ctx_data.bindings.iter_mut() {
                for machine in machines.iter_mut() {
                    if let Some(hp) = machine.hold_progress(now) {
                        self.hold_progress_cache.insert(action.index(), hp);
                    }
                }
            }

            // Sort bindings by priority/specificity/declaration_order
            let mut ctx_entries: Vec<(A, usize)> = Vec::new();
            for (&action, machines) in ctx_data.bindings.iter() {
                for (idx, _) in machines.iter().enumerate() {
                    ctx_entries.push((action, idx));
                }
            }

            ctx_entries.sort_by_key(|&(action, idx)| {
                let m = &ctx_data.bindings[&action][idx];
                (
                    std::cmp::Reverse(m.binding.priority.unwrap_or(0)),
                    std::cmp::Reverse(m.specificity()),
                    m.declaration_order,
                )
            });

            // Evaluate active machines, arbitrate
            for (action, idx) in ctx_entries {
                let action_idx = action.index();
                let signal_kind = action.signal_kind();
                let machine = &ctx_data.bindings[&action][idx];

                // Skip if trigger source is consumed
                if is_consumed(&machine.binding.trigger, &consumed) {
                    continue;
                }

                // Skip if machine is not producing signal AND has no pending phases
                let has_pending = !machine.pending_phases.is_empty();
                if !machine.signal_active && !has_pending {
                    // Still consume if binding says so and trigger is active
                    if machine.binding.consumes
                        && source_active(&machine.binding.trigger, &self.input_state)
                    {
                        insert_consumed_keys(&machine.binding.trigger, &mut consumed);
                    }
                    continue;
                }

                // Compute signal from current input state
                let signal = if machine.signal_active {
                    let raw = compute_signal(
                        &machine.binding.trigger,
                        signal_kind,
                        &self.input_state,
                    );
                    let processed = apply_axis_processing(raw, &machine.binding);

                    // For timed bindings, use processed or fallback to active signal
                    if machine.binding.timing.is_some() && processed.is_default() {
                        match signal_kind {
                            SignalKind::Bool => RawSignal::Bool(true),
                            SignalKind::F32 => RawSignal::F32(1.0),
                            SignalKind::F32x2 => RawSignal::F32x2([1.0, 0.0]),
                        }
                    } else {
                        processed
                    }
                } else {
                    // Inactive but has pending phases — use default signal
                    RawSignal::default_for(signal_kind)
                };

                // Multi-binding arbitration: keep highest magnitude
                let mag = signal.magnitude();
                if let Some(current) = winners.get(&action_idx) {
                    if mag <= current.signal.magnitude() {
                        if machine.binding.consumes {
                            insert_consumed_keys(&machine.binding.trigger, &mut consumed);
                        }
                        continue;
                    }
                }

                winners.insert(
                    action_idx,
                    WinnerInfo {
                        signal,
                        timestamp: self.last_event_timestamp,
                        threshold: machine.binding.threshold,
                        phases: machine.pending_phases.clone(),
                        has_timing: machine.binding.timing.is_some(),
                        context: *ctx_id,
                    },
                );

                if machine.binding.consumes {
                    insert_consumed_keys(&machine.binding.trigger, &mut consumed);
                }
            }
        }

        // Phase 2: Emit — diff winners against storage, emit events.
        for action_idx in 0..A::count() {
            let prev = <A::Storage as StorageOps<A>>::get(&self.storage, action_idx);
            let signal_kind = <A::Storage as StorageOps<A>>::signal_kind(action_idx);
            let winner = winners.get(&action_idx);
            let new_val = winner
                .map(|w| w.signal)
                .unwrap_or_else(|| RawSignal::default_for(signal_kind));
            let timestamp = winner.map(|w| w.timestamp).unwrap_or(now);

            let action = A::from_index(action_idx);
            let events_disabled = winner
                .map(|w| {
                    self.contexts
                        .get(&w.context)
                        .map(|ctx| ctx.events_disabled.contains(&action))
                        .unwrap_or(false)
                })
                .unwrap_or(false);

            if let Some(w) = winner {
                if w.has_timing {
                    // Timed bindings: emit events based on phases from state machine
                    if !w.phases.is_empty() {
                        if new_val != prev {
                            <A::Storage as StorageOps<A>>::set(
                                &mut self.storage,
                                action_idx,
                                new_val,
                            );
                        }
                        if !events_disabled {
                            for &phase in &w.phases {
                                let event =
                                    A::make_event(action_idx, new_val, prev, timestamp, phase);
                                self.events.push(event);
                            }
                        }
                    } else if new_val != prev {
                        <A::Storage as StorageOps<A>>::set(
                            &mut self.storage,
                            action_idx,
                            new_val,
                        );
                    }
                } else {
                    if prev != new_val {
                        let threshold_met = match signal_kind {
                            SignalKind::Bool => true,
                            SignalKind::F32 | SignalKind::F32x2 => {
                                let threshold = w.threshold.unwrap_or(0.01);
                                signal_change_magnitude(prev, new_val) >= threshold
                            }
                        };

                        if threshold_met {
                            <A::Storage as StorageOps<A>>::set(
                                &mut self.storage,
                                action_idx,
                                new_val,
                            );
                            if !events_disabled {
                                let event = A::make_event(
                                    action_idx,
                                    new_val,
                                    prev,
                                    timestamp,
                                    Phase::Completed,
                                );
                                self.events.push(event);
                            }
                        }
                    }
                }
            } else {
                if prev != new_val {
                    <A::Storage as StorageOps<A>>::set(
                        &mut self.storage,
                        action_idx,
                        new_val,
                    );
                    let event = A::make_event(
                        action_idx,
                        new_val,
                        prev,
                        timestamp,
                        Phase::Completed,
                    );
                    self.events.push(event);
                }
            }
        }

        // Clear pending phases on active context machines
        for ctx_id in &active_contexts {
            if let Some(ctx_data) = self.contexts.get_mut(ctx_id) {
                for machines in ctx_data.bindings.values_mut() {
                    for machine in machines.iter_mut() {
                        machine.pending_phases.clear();
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Free functions — signal computation and helpers
// ---------------------------------------------------------------------------

fn compute_signal(source: &Source, signal_kind: SignalKind, input: &InputState) -> RawSignal {
    match source {
        Source::Key(code) => {
            let held = input.held_keys.contains(code);
            match signal_kind {
                SignalKind::Bool => RawSignal::Bool(held),
                SignalKind::F32 => RawSignal::F32(if held { 1.0 } else { 0.0 }),
                SignalKind::F32x2 => {
                    RawSignal::F32x2(if held { [1.0, 0.0] } else { [0.0, 0.0] })
                }
            }
        }
        Source::MouseButton(btn) => {
            let held = input.held_mouse_buttons.contains(btn);
            match signal_kind {
                SignalKind::Bool => RawSignal::Bool(held),
                SignalKind::F32 => RawSignal::F32(if held { 1.0 } else { 0.0 }),
                SignalKind::F32x2 => {
                    RawSignal::F32x2(if held { [1.0, 0.0] } else { [0.0, 0.0] })
                }
            }
        }
        Source::MouseDelta => {
            let dx = input.mouse_delta[0] as f32;
            let dy = input.mouse_delta[1] as f32;
            match signal_kind {
                SignalKind::F32x2 => RawSignal::F32x2([dx, dy]),
                SignalKind::F32 => RawSignal::F32(dx),
                SignalKind::Bool => RawSignal::Bool(dx != 0.0 || dy != 0.0),
            }
        }
        Source::MouseAxis(axis) => {
            let val = match axis {
                Axis::X => input.mouse_delta[0] as f32,
                Axis::Y => input.mouse_delta[1] as f32,
            };
            match signal_kind {
                SignalKind::F32 => RawSignal::F32(val),
                SignalKind::F32x2 => RawSignal::F32x2([val, 0.0]),
                SignalKind::Bool => RawSignal::Bool(val != 0.0),
            }
        }
        Source::Scroll => {
            let dx = input.scroll_delta[0] as f32;
            let dy = input.scroll_delta[1] as f32;
            match signal_kind {
                SignalKind::F32x2 => RawSignal::F32x2([dx, dy]),
                SignalKind::F32 => RawSignal::F32(dy),
                SignalKind::Bool => RawSignal::Bool(dx != 0.0 || dy != 0.0),
            }
        }
        Source::ScrollAxis(axis) => {
            let val = match axis {
                Axis::X => input.scroll_delta[0] as f32,
                Axis::Y => input.scroll_delta[1] as f32,
            };
            match signal_kind {
                SignalKind::F32 => RawSignal::F32(val),
                SignalKind::F32x2 => RawSignal::F32x2([val, 0.0]),
                SignalKind::Bool => RawSignal::Bool(val != 0.0),
            }
        }
        Source::GamepadButton(btn) => {
            let held = input
                .held_gamepad_buttons
                .values()
                .any(|set| set.contains(btn));
            match signal_kind {
                SignalKind::Bool => RawSignal::Bool(held),
                SignalKind::F32 => RawSignal::F32(if held { 1.0 } else { 0.0 }),
                SignalKind::F32x2 => {
                    RawSignal::F32x2(if held { [1.0, 0.0] } else { [0.0, 0.0] })
                }
            }
        }
        Source::GamepadAxis(axis) => {
            let val = input.gamepad_axes.get(axis).copied().unwrap_or(0.0);
            match signal_kind {
                SignalKind::F32 => RawSignal::F32(val),
                SignalKind::F32x2 => RawSignal::F32x2([val, 0.0]),
                SignalKind::Bool => RawSignal::Bool(val.abs() > 0.5),
            }
        }
        Source::GamepadStick(stick) => {
            let (ax, ay) = stick_axes(*stick);
            let x = input.gamepad_axes.get(&ax).copied().unwrap_or(0.0);
            let y = input.gamepad_axes.get(&ay).copied().unwrap_or(0.0);
            match signal_kind {
                SignalKind::F32x2 => RawSignal::F32x2([x, y]),
                SignalKind::F32 => RawSignal::F32(x),
                SignalKind::Bool => RawSignal::Bool(x != 0.0 || y != 0.0),
            }
        }
        Source::CompositeKeys(map) => {
            let mut x: f32 = 0.0;
            let mut y: f32 = 0.0;
            for (key, axis, contribution) in &map.mappings {
                if input.held_keys.contains(key) {
                    match axis {
                        Axis::X => x += contribution,
                        Axis::Y => y += contribution,
                    }
                }
            }
            match signal_kind {
                SignalKind::F32x2 => RawSignal::F32x2([x, y]),
                SignalKind::F32 => RawSignal::F32((x * x + y * y).sqrt()),
                SignalKind::Bool => RawSignal::Bool(x != 0.0 || y != 0.0),
            }
        }
    }
}

fn apply_axis_processing(raw: RawSignal, binding: &Binding) -> RawSignal {
    match raw {
        RawSignal::Bool(_) => raw,
        RawSignal::F32(v) => {
            let signed = is_signed_source(&binding.trigger);
            RawSignal::F32(axis::process_f32(v, binding, signed))
        }
        RawSignal::F32x2(v) => RawSignal::F32x2(axis::process_f32x2(v, binding)),
    }
}

fn stick_axes(stick: GamepadStick) -> (GamepadAxisKind, GamepadAxisKind) {
    match stick {
        GamepadStick::Left => (GamepadAxisKind::LeftStickX, GamepadAxisKind::LeftStickY),
        GamepadStick::Right => (GamepadAxisKind::RightStickX, GamepadAxisKind::RightStickY),
    }
}

fn is_signed_source(source: &Source) -> bool {
    matches!(
        source,
        Source::MouseDelta
            | Source::MouseAxis(_)
            | Source::Scroll
            | Source::ScrollAxis(_)
            | Source::GamepadAxis(GamepadAxisKind::LeftStickX)
            | Source::GamepadAxis(GamepadAxisKind::LeftStickY)
            | Source::GamepadAxis(GamepadAxisKind::RightStickX)
            | Source::GamepadAxis(GamepadAxisKind::RightStickY)
            | Source::GamepadStick(_)
            | Source::CompositeKeys(_)
    )
}

fn signal_change_magnitude(prev: RawSignal, new: RawSignal) -> f32 {
    match (prev, new) {
        (RawSignal::Bool(_), RawSignal::Bool(_)) => 1.0,
        (RawSignal::F32(a), RawSignal::F32(b)) => (b - a).abs(),
        (RawSignal::F32x2([ax, ay]), RawSignal::F32x2([bx, by])) => {
            let dx = bx - ax;
            let dy = by - ay;
            (dx * dx + dy * dy).sqrt()
        }
        _ => 0.0,
    }
}

fn sources_overlap(a: &Source, b: &Source) -> bool {
    match (a, b) {
        (Source::Key(ka), Source::Key(kb)) => ka == kb,
        (Source::MouseButton(ma), Source::MouseButton(mb)) => ma == mb,
        (Source::MouseDelta, Source::MouseDelta)
        | (Source::MouseDelta, Source::MouseAxis(_))
        | (Source::MouseAxis(_), Source::MouseDelta) => true,
        (Source::MouseAxis(a), Source::MouseAxis(b)) => a == b,
        (Source::Scroll, Source::Scroll)
        | (Source::Scroll, Source::ScrollAxis(_))
        | (Source::ScrollAxis(_), Source::Scroll) => true,
        (Source::ScrollAxis(a), Source::ScrollAxis(b)) => a == b,
        (Source::GamepadButton(ga), Source::GamepadButton(gb)) => ga == gb,
        (Source::GamepadAxis(aa), Source::GamepadAxis(ab)) => aa == ab,
        (Source::GamepadStick(sa), Source::GamepadStick(sb)) => sa == sb,
        // CompositeKeys overlap if any constituent key overlaps
        (Source::CompositeKeys(ma), Source::CompositeKeys(mb)) => {
            ma.mappings.iter().any(|(ka, _, _)| {
                mb.mappings.iter().any(|(kb, _, _)| ka == kb)
            })
        }
        (Source::Key(k), Source::CompositeKeys(m))
        | (Source::CompositeKeys(m), Source::Key(k)) => {
            m.mappings.iter().any(|(mk, _, _)| mk == k)
        }
        // GamepadStick overlaps with its constituent axes
        (Source::GamepadStick(stick), Source::GamepadAxis(axis))
        | (Source::GamepadAxis(axis), Source::GamepadStick(stick)) => {
            let (ax, ay) = stick_axes(*stick);
            *axis == ax || *axis == ay
        }
        _ => false,
    }
}
