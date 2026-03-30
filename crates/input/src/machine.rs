use std::time::Duration;

use smallvec::SmallVec;

use crate::action::Phase;
use crate::binding::{Binding, TimingModifier};
use crate::input_event::{InputEvent, InputEventKind};
use crate::source::Source;

// ---------------------------------------------------------------------------
// Node — static machine structure
// ---------------------------------------------------------------------------

/// A single state in a binding's activation state machine.
///
/// Each binding is compiled into a linear chain of nodes (`Vec<(Node, NodeMeta)>`).
/// Node 0 is always the entry point; failure/cancel/timeout resets to node 0.
#[derive(Debug, Clone)]
pub(crate) enum Node {
    /// Wait for source to activate.
    ///
    /// **Event-driven** sources (Key, MouseButton, GamepadButton): advance on
    /// matching press event in `on_event()`.
    /// **State-driven** sources (analog/composite): advance when
    /// `source_active()` becomes true in `tick()`.
    WaitActivation {
        source: Source,
        timeout: Option<Duration>,
        /// If true, timeout is measured from `sequence_start` instead of
        /// `entered_at`. Used for double-tap (measure from first press).
        timeout_from_sequence_start: bool,
    },
    /// Wait for source to deactivate.
    ///
    /// Event-driven: advance on release event. State-driven: advance when
    /// `!source_active()` in `tick()`.
    WaitDeactivation {
        source: Source,
        /// For tap: max time allowed before cancel (checked at release time).
        timeout: Option<Duration>,
    },
    /// Source must remain active for `duration`. Release cancels.
    HoldTimer { source: Source, duration: Duration },
    /// Producing signal. Deactivates when source becomes inactive.
    Active { source: Source },
    /// One-frame signal pulse. Auto-resets on next `tick()`.
    Pulse,
}

/// Phase emission metadata for a node.
#[derive(Debug, Clone, Default)]
pub(crate) struct NodeMeta {
    /// Phase emitted when advancing INTO this node.
    pub on_enter: Option<Phase>,
    /// Phase emitted when this node is canceled (timeout, early release, strict).
    pub on_cancel: Option<Phase>,
}

// ---------------------------------------------------------------------------
// MachineRuntime — minimal per-binding runtime state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct MachineRuntime {
    pub current_node: usize,
    pub entered_at: Duration,
    /// Preserved timestamp from an earlier node for timeout measurement.
    /// Set when entering the first timing-related node (e.g., first press of
    /// a double-tap chain).
    pub sequence_start: Duration,
}

impl Default for MachineRuntime {
    fn default() -> Self {
        Self {
            current_node: 0,
            entered_at: Duration::ZERO,
            sequence_start: Duration::ZERO,
        }
    }
}

// ---------------------------------------------------------------------------
// BindingMachine — replaces LiveBinding
// ---------------------------------------------------------------------------

/// A binding compiled into an explicit state machine. Replaces the old
/// `LiveBinding` + `AfterState` + `TimingState` combination.
pub(crate) struct BindingMachine {
    // Static structure
    nodes: Vec<(Node, NodeMeta)>,
    chords: Vec<Source>,
    preconditions: Vec<Source>,
    strict: bool,

    /// Original binding, kept for axis processing (`&Binding`), the public
    /// `bindings()` API, `specificity()`, and signal config fields.
    pub binding: Binding,
    pub declaration_order: usize,

    // Runtime
    state: MachineRuntime,
    /// Is the current node Active or Pulse?
    pub signal_active: bool,
    /// Phases to emit this frame (may accumulate multiple on same-frame transitions).
    pub pending_phases: SmallVec<[Phase; 2]>,
    /// When true, the Pulse node has been active for one frame and should be
    /// reset on the next `expire_pulse()` call.
    pulse_needs_reset: bool,
    /// Per-chord activation tracking. Parallel to `chords` — true when the
    /// chord source has been pressed within this machine's lifecycle (since
    /// last reset). Cleared on context switch via `reset()`.
    chord_held: Vec<bool>,
}

// ---------------------------------------------------------------------------
// Source classification
// ---------------------------------------------------------------------------

/// Returns true for sources that produce discrete press/release events.
fn is_event_driven(source: &Source) -> bool {
    matches!(
        source,
        Source::Key(_) | Source::MouseButton(_) | Source::GamepadButton(_)
    )
}

/// Check if a source matches an input event kind for press or release.
fn source_matches_event(source: &Source, event: &InputEventKind, pressed: bool) -> bool {
    match (source, event) {
        (
            Source::Key(code),
            InputEventKind::Key {
                code: ec,
                pressed: ep,
            },
        ) => code == ec && *ep == pressed,
        (
            Source::MouseButton(btn),
            InputEventKind::MouseButton {
                button,
                pressed: ep,
            },
        ) => btn == button && *ep == pressed,
        (
            Source::GamepadButton(btn),
            InputEventKind::GamepadButton {
                button,
                pressed: ep,
                ..
            },
        ) => btn == button && *ep == pressed,
        _ => false,
    }
}

/// Check if a source is currently active (held/non-zero).
pub(crate) fn source_active(source: &Source, input: &super::input_map::InputState) -> bool {
    use crate::source::Axis;

    match source {
        Source::Key(code) => input.held_keys.contains(code),
        Source::MouseButton(btn) => input.held_mouse_buttons.contains(btn),
        Source::GamepadButton(btn) => input
            .held_gamepad_buttons
            .values()
            .any(|set| set.contains(btn)),
        Source::MouseDelta => input.mouse_delta[0] != 0.0 || input.mouse_delta[1] != 0.0,
        Source::MouseAxis(Axis::X) => input.mouse_delta[0] != 0.0,
        Source::MouseAxis(Axis::Y) => input.mouse_delta[1] != 0.0,
        Source::Scroll => input.scroll_delta[0] != 0.0 || input.scroll_delta[1] != 0.0,
        Source::ScrollAxis(Axis::X) => input.scroll_delta[0] != 0.0,
        Source::ScrollAxis(Axis::Y) => input.scroll_delta[1] != 0.0,
        Source::GamepadAxis(axis) => input
            .gamepad_axes
            .get(axis)
            .map(|v| *v != 0.0)
            .unwrap_or(false),
        Source::GamepadStick(stick) => {
            let (ax, ay) = stick_axes(*stick);
            let x = input.gamepad_axes.get(&ax).copied().unwrap_or(0.0);
            let y = input.gamepad_axes.get(&ay).copied().unwrap_or(0.0);
            x != 0.0 || y != 0.0
        }
        Source::CompositeKeys(map) => map
            .mappings
            .iter()
            .any(|(k, _, _)| input.held_keys.contains(k)),
    }
}

fn stick_axes(
    stick: crate::gamepad::GamepadStick,
) -> (
    crate::gamepad::GamepadAxisKind,
    crate::gamepad::GamepadAxisKind,
) {
    use crate::gamepad::GamepadAxisKind;
    match stick {
        crate::gamepad::GamepadStick::Left => {
            (GamepadAxisKind::LeftStickX, GamepadAxisKind::LeftStickY)
        }
        crate::gamepad::GamepadStick::Right => {
            (GamepadAxisKind::RightStickX, GamepadAxisKind::RightStickY)
        }
    }
}

// ---------------------------------------------------------------------------
// Construction: Binding → BindingMachine
// ---------------------------------------------------------------------------

impl BindingMachine {
    /// Compile a `Binding` into a state machine.
    pub fn from_binding(binding: Binding, declaration_order: usize) -> Self {
        let mut nodes: Vec<(Node, NodeMeta)> = Vec::new();

        let trigger = binding.trigger.clone();
        // 1. After-condition prefix
        for (i, after_cond) in binding.after_conditions.iter().enumerate() {
            let timeout = if i == 0 {
                None // first condition: wait indefinitely
            } else {
                Some(binding.after_conditions[i - 1].window)
            };
            nodes.push((
                Node::WaitActivation {
                    source: after_cond.binding.trigger.clone(),
                    timeout,
                    timeout_from_sequence_start: false,
                },
                NodeMeta::default(),
            ));
        }

        // 2. Trigger WaitActivation
        let trigger_timeout = binding
            .after_conditions
            .last()
            .map(|c| c.window);
        nodes.push((
            Node::WaitActivation {
                source: trigger.clone(),
                timeout: trigger_timeout,
                timeout_from_sequence_start: false,
            },
            NodeMeta::default(),
        ));

        // 3. Timing suffix
        match &binding.timing {
            None => {
                nodes.push((
                    Node::Active {
                        source: trigger.clone(),
                    },
                    NodeMeta::default(),
                ));
            }
            Some(TimingModifier::Hold(dur)) => {
                nodes.push((
                    Node::HoldTimer {
                        source: trigger.clone(),
                        duration: *dur,
                    },
                    NodeMeta {
                        on_enter: Some(Phase::Started),
                        on_cancel: Some(Phase::Canceled),
                    },
                ));
                nodes.push((
                    Node::Active {
                        source: trigger.clone(),
                    },
                    NodeMeta {
                        on_enter: Some(Phase::Completed),
                        ..NodeMeta::default()
                    },
                ));
            }
            Some(TimingModifier::Tap(dur)) => {
                nodes.push((
                    Node::WaitDeactivation {
                        source: trigger.clone(),
                        timeout: Some(*dur),
                    },
                    NodeMeta {
                        on_enter: Some(Phase::Started),
                        on_cancel: Some(Phase::Canceled),
                    },
                ));
                nodes.push((
                    Node::Pulse,
                    NodeMeta {
                        on_enter: Some(Phase::Completed),
                        ..NodeMeta::default()
                    },
                ));
            }
            Some(TimingModifier::DoubleTap(window)) => {
                // The trigger's WaitActivation was already pushed above.
                // Now add: WaitDeactivation → WaitActivation(timeout, from_sequence_start) → Active
                //
                // Started is emitted on the first press (entering WaitDeactivation),
                // matching the old behavior where Idle → WaitSecond emits Started.
                nodes.push((
                    Node::WaitDeactivation {
                        source: trigger.clone(),
                        timeout: None,
                    },
                    NodeMeta {
                        on_enter: Some(Phase::Started),
                        ..NodeMeta::default()
                    },
                ));
                nodes.push((
                    Node::WaitActivation {
                        source: trigger.clone(),
                        timeout: Some(*window),
                        timeout_from_sequence_start: true,
                    },
                    NodeMeta {
                        on_cancel: Some(Phase::Canceled),
                        ..NodeMeta::default()
                    },
                ));
                nodes.push((
                    Node::Active {
                        source: trigger.clone(),
                    },
                    NodeMeta {
                        on_enter: Some(Phase::Completed),
                        ..NodeMeta::default()
                    },
                ));
            }
        }

        // Extract chord and precondition sources
        let chords: Vec<Source> = binding
            .and_conditions
            .iter()
            .map(|c| c.trigger.clone())
            .collect();
        let chord_held = vec![false; chords.len()];
        let preconditions = binding.preconditions.clone();
        let strict = binding.strict;

        Self {
            nodes,
            chords,
            preconditions,
            strict,
            binding,
            declaration_order,
            state: MachineRuntime::default(),
            signal_active: false,
            pending_phases: SmallVec::new(),
            pulse_needs_reset: false,
            chord_held,
        }
    }

    // -- Accessors -----------------------------------------------------------

    pub fn specificity(&self) -> usize {
        self.binding.specificity()
    }

    /// Hold progress in `[0.0, 1.0]`, or `None` if not in a hold-related node.
    pub fn hold_progress(&self, now: Duration) -> Option<f32> {
        let (node, _) = &self.nodes[self.state.current_node];
        match node {
            Node::HoldTimer { duration, .. } => {
                let elapsed = now.saturating_sub(self.state.entered_at).as_secs_f32();
                let dur = duration.as_secs_f32();
                if dur <= 0.0 {
                    Some(1.0)
                } else {
                    Some((elapsed / dur).clamp(0.0, 1.0))
                }
            }
            Node::Active { .. } => {
                // If we reached Active after a HoldTimer, progress is 1.0
                if self.state.current_node > 0 {
                    if let (Node::HoldTimer { .. }, _) =
                        &self.nodes[self.state.current_node - 1]
                    {
                        return Some(1.0);
                    }
                }
                None
            }
            _ => None,
        }
    }

    // -- State machine advancement --------------------------------------------

    /// Advance the state machine in response to an event.
    ///
    /// Physical input events (key presses, mouse motion, etc.) drive
    /// event-driven transitions. The synthetic `InputEventKind::Tick` event,
    /// sent once per frame from `end_frame()`, drives time-based transitions
    /// (hold timers, timeouts, state-driven source checks, pulse expiry).
    pub fn advance(
        &mut self,
        event: &InputEvent,
        input_state: &super::input_map::InputState,
    ) {
        let is_tick = matches!(event.kind, InputEventKind::Tick);
        let ts = event.timestamp;

        // Update event-driven chord tracking from physical events
        if !is_tick {
            for (i, chord) in self.chords.iter().enumerate() {
                if source_matches_event(chord, &event.kind, true) {
                    self.chord_held[i] = true;
                } else if source_matches_event(chord, &event.kind, false) {
                    self.chord_held[i] = false;
                }
            }
        }

        // Clone the current node to avoid borrow conflict with &mut self.
        let (node, _meta) = self.nodes[self.state.current_node].clone();

        match &node {
            Node::WaitActivation {
                source,
                timeout,
                timeout_from_sequence_start,
            } => {
                let event_driven = is_event_driven(source);

                // Event-driven press check
                if !is_tick && event_driven && source_matches_event(source, &event.kind, true) {
                    // Check timeout before advancing (e.g., double-tap window)
                    if let Some(dur) = timeout {
                        let basis = if *timeout_from_sequence_start {
                            self.state.sequence_start
                        } else {
                            self.state.entered_at
                        };
                        if ts.saturating_sub(basis) > *dur {
                            // Timeout expired — cancel and retry from node 0.
                            // The press may start a new sequence.
                            self.cancel(ts);
                            let (new_node, _) = &self.nodes[self.state.current_node];
                            if let Node::WaitActivation { source: s0, .. } = new_node {
                                if is_event_driven(s0)
                                    && source_matches_event(s0, &event.kind, true)
                                    && self.conditions_met(input_state)
                                {
                                    self.advance_to(self.state.current_node + 1, ts);
                                }
                            }
                            return;
                        }
                    }
                    if self.conditions_met(input_state) {
                        self.advance_to(self.state.current_node + 1, ts);
                    }
                    return;
                }

                // State-driven activation check (tick only)
                if is_tick
                    && !event_driven
                    && source_active(source, input_state)
                    && self.conditions_met(input_state)
                {
                    self.advance_to(self.state.current_node + 1, ts);
                    return;
                }

                // Timeout expiry (tick only, for sequence steps)
                if is_tick {
                    if let Some(dur) = timeout {
                        let basis = if *timeout_from_sequence_start {
                            self.state.sequence_start
                        } else {
                            self.state.entered_at
                        };
                        if ts.saturating_sub(basis) > *dur {
                            self.cancel(ts);
                            return;
                        }
                    }
                }

                // Strict mode: unrelated physical event while in a sequence step
                if !is_tick && self.strict && self.state.current_node > 0 {
                    if self.is_unrelated_event(event) {
                        self.reset_to(0, ts);
                    }
                }
            }

            Node::WaitDeactivation { source, timeout } => {
                let event_driven = is_event_driven(source);

                // Event-driven release check
                if !is_tick && event_driven && source_matches_event(source, &event.kind, false) {
                    if let Some(dur) = timeout {
                        if ts.saturating_sub(self.state.entered_at) < *dur {
                            self.advance_to(self.state.current_node + 1, ts);
                        } else {
                            self.cancel(ts);
                        }
                    } else {
                        self.advance_to(self.state.current_node + 1, ts);
                    }
                    return;
                }

                // State-driven deactivation check (tick only)
                if is_tick && !event_driven && !source_active(source, input_state) {
                    self.advance_to(self.state.current_node + 1, ts);
                }
            }

            Node::HoldTimer {
                source, duration, ..
            } => {
                // Event-driven release → cancel
                if !is_tick
                    && is_event_driven(source)
                    && source_matches_event(source, &event.kind, false)
                {
                    self.cancel(ts);
                    return;
                }

                // Tick: timer completion, state checks
                if is_tick {
                    if ts.saturating_sub(self.state.entered_at) >= *duration {
                        self.advance_to(self.state.current_node + 1, ts);
                        return;
                    }
                    if !source_active(source, input_state) {
                        self.cancel(ts);
                        return;
                    }
                    if !self.conditions_met(input_state) {
                        self.cancel(ts);
                    }
                }
            }

            Node::Active { source } => {
                // Event-driven release → deactivate
                if !is_tick
                    && is_event_driven(source)
                    && source_matches_event(source, &event.kind, false)
                {
                    self.deactivate(ts);
                    return;
                }

                // Tick: state checks for source/chord deactivation
                if is_tick {
                    if !source_active(source, input_state) {
                        self.deactivate(ts);
                    } else if !self.conditions_met(input_state) {
                        self.deactivate(ts);
                    }
                }
            }

            Node::Pulse => {
                // Pulse expires on the Tick AFTER the frame it was created.
                // On the first Tick, mark for reset. On the second, reset.
                if is_tick {
                    if self.pulse_needs_reset {
                        self.reset_to(0, ts);
                        self.signal_active = false;
                        self.pulse_needs_reset = false;
                    } else {
                        self.pulse_needs_reset = true;
                    }
                }
            }
        }
    }

    // -- Transition helpers -------------------------------------------------

    fn advance_to(&mut self, idx: usize, ts: Duration) {
        debug_assert!(idx < self.nodes.len(), "advance_to out of bounds: {idx}");

        // Preserve sequence_start: set it when leaving the trigger's
        // WaitActivation for the first time in a timing chain.
        // For double-tap, this is the first press timestamp.
        let old_node = &self.nodes[self.state.current_node].0;
        if matches!(old_node, Node::WaitActivation { .. }) {
            // If advancing from a WaitActivation, record as potential sequence_start
            self.state.sequence_start = ts;
        }

        self.state.current_node = idx;
        self.state.entered_at = ts;

        let (node, meta) = &self.nodes[idx];
        self.signal_active = matches!(node, Node::Active { .. } | Node::Pulse);

        if let Some(phase) = meta.on_enter {
            self.pending_phases.push(phase);
        }
    }

    fn cancel(&mut self, ts: Duration) {
        let (_node, meta) = &self.nodes[self.state.current_node];
        if let Some(phase) = meta.on_cancel {
            self.pending_phases.push(phase);
        }
        self.reset_to(0, ts);
        self.signal_active = false;
    }

    /// Deactivate from Active state. For hold bindings that completed,
    /// emits Completed as the deactivation event.
    fn deactivate(&mut self, ts: Duration) {
        // If we were in Active after a HoldTimer, emit Completed for deactivation
        if self.state.current_node > 0 {
            if let (Node::HoldTimer { .. }, _) = &self.nodes[self.state.current_node - 1] {
                self.pending_phases.push(Phase::Completed);
            }
        }
        self.reset_to(0, ts);
        self.signal_active = false;
    }

    /// Silent reset (strict invalidation, pulse auto-reset).
    fn reset_to(&mut self, idx: usize, ts: Duration) {
        self.state.current_node = idx;
        self.state.entered_at = ts;
        self.state.sequence_start = ts;
    }

    /// Event-driven chord check: all chord sources must have been activated
    /// within this machine's lifecycle (since last reset).
    fn chords_met(&self) -> bool {
        self.chord_held.iter().all(|&held| held)
    }

    /// Precondition check: all precondition sources must be currently active
    /// in the global physical input state. Context-independent.
    fn preconditions_met(&self, input_state: &super::input_map::InputState) -> bool {
        self.preconditions
            .iter()
            .all(|src| source_active(src, input_state))
    }

    /// Returns true when all conditions (chords + preconditions) are satisfied.
    fn conditions_met(&self, input_state: &super::input_map::InputState) -> bool {
        self.chords_met() && self.preconditions_met(input_state)
    }

    /// Reset all runtime state. Called on context activation to ensure
    /// no stale timing/chord state carries over from a prior context.
    pub(crate) fn reset(&mut self) {
        self.state = MachineRuntime::default();
        self.signal_active = false;
        self.pending_phases.clear();
        self.pulse_needs_reset = false;
        self.chord_held.fill(false);
    }

    /// Returns true if the event doesn't match ANY source in the node chain
    /// (checks both press and release). Used for strict mode invalidation.
    fn is_unrelated_event(&self, event: &InputEvent) -> bool {
        for (node, _) in &self.nodes {
            let source = match node {
                Node::WaitActivation { source, .. }
                | Node::WaitDeactivation { source, .. }
                | Node::HoldTimer { source, .. }
                | Node::Active { source } => source,
                Node::Pulse => continue,
            };
            if source_matches_event(source, &event.kind, true)
                || source_matches_event(source, &event.kind, false)
            {
                return false;
            }
        }
        // Also check chord and precondition sources
        for chord in &self.chords {
            if source_matches_event(chord, &event.kind, true)
                || source_matches_event(chord, &event.kind, false)
            {
                return false;
            }
        }
        for pre in &self.preconditions {
            if source_matches_event(pre, &event.kind, true)
                || source_matches_event(pre, &event.kind, false)
            {
                return false;
            }
        }
        true
    }
}
