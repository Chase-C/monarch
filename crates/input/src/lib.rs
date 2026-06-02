use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;
use std::time::Duration;

extern crate self as monarch_input;
pub use monarch_input_macros::InputActions;

#[derive(Debug, Clone, PartialEq)]
pub struct InputEvent {
    pub kind: InputEventKind,
    pub timestamp: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputEventKind {
    Key {
        code: KeyCode,
        pressed: bool,
    },
    MouseButton {
        button: MouseButton,
        pressed: bool,
    },
    MouseMotion {
        dx: f32,
        dy: f32,
    },
    Scroll {
        dx: f32,
        dy: f32,
    },
    GamepadButton {
        gamepad: GamepadId,
        button: GamepadButton,
        pressed: bool,
    },
    GamepadAxis {
        gamepad: GamepadId,
        axis: GamepadAxisKind,
        value: f32,
    },
    GamepadConnected {
        gamepad: GamepadId,
    },
    GamepadDisconnected {
        gamepad: GamepadId,
    },
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KeyCode {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum GamepadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftStick,
    RightStick,
    Start,
    Select,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum GamepadAxisKind {
    LeftStickX,
    LeftStickY,
    RightStickX,
    RightStickY,
    LeftTrigger,
    RightTrigger,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum GamepadStick {
    Left,
    Right,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum GamepadTrigger {
    Left,
    Right,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub struct GamepadId(pub u64);

pub trait InputSource {
    type Event;
    fn translate(
        &self,
        event: &Self::Event,
    ) -> Option<InputEvent>;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ActionKind {
    Discrete,
    Trigger,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Phase {
    Activated,
    Deactivated,
    Changed,
}

pub trait ActionStorage<A>: Default {
    fn set_discrete(
        &mut self,
        action: A,
        current: bool,
        pressed: bool,
        released: bool,
    );

    fn set_f32(
        &mut self,
        _action: A,
        _value: f32,
    ) {
    }
}

pub trait ActionEvent<A> {
    fn discrete(
        action: A,
        phase: Phase,
        timestamp: Duration,
    ) -> Self;

    fn f32(
        _action: A,
        _phase: Phase,
        _value: f32,
        _timestamp: Duration,
    ) -> Self
    where
        Self: Sized,
    {
        panic!("f32 events are not implemented for this InputActions type")
    }
}

pub trait InputActions: Copy + 'static {
    type Storage: ActionStorage<Self> + Default;
    type Event: ActionEvent<Self>;
    fn kind(self) -> ActionKind;
    fn variants() -> &'static [Self];
}

#[derive(Debug, Default)]
pub struct InputState {
    held_keys: HashSet<KeyCode>,
    held_mouse_buttons: HashSet<MouseButton>,
    held_gamepad_buttons: HashSet<(GamepadId, GamepadButton)>,
    gamepad_axes: HashMap<(GamepadId, GamepadAxisKind), f32>,
    connected_gamepads: HashSet<GamepadId>,
    listening_placeholder_active: bool,
    raw_transient_placeholder_active: bool,
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn handle(
        &mut self,
        event: &InputEvent,
    ) {
        match event.kind {
            InputEventKind::Key { code, pressed } => set_membership(&mut self.held_keys, code, pressed),
            InputEventKind::MouseButton { button, pressed } => {
                set_membership(&mut self.held_mouse_buttons, button, pressed)
            },
            InputEventKind::MouseMotion { .. } | InputEventKind::Scroll { .. } => {},
            InputEventKind::GamepadButton {
                gamepad,
                button,
                pressed,
            } => set_membership(&mut self.held_gamepad_buttons, (gamepad, button), pressed),
            InputEventKind::GamepadAxis { gamepad, axis, value } => {
                self.gamepad_axes.insert((gamepad, axis), value);
            },
            InputEventKind::GamepadConnected { gamepad } => {
                self.connected_gamepads.insert(gamepad);
            },
            InputEventKind::GamepadDisconnected { gamepad } => {
                self.connected_gamepads.remove(&gamepad);
                self.held_gamepad_buttons.retain(|(id, _)| *id != gamepad);
                self.gamepad_axes.retain(|(id, _), _| *id != gamepad);
            },
        }
    }
    pub fn reset(&mut self) {
        self.held_keys.clear();
        self.held_mouse_buttons.clear();
        self.held_gamepad_buttons.clear();
        self.gamepad_axes.clear();
        self.listening_placeholder_active = false;
        self.raw_transient_placeholder_active = false;
    }
    pub(crate) fn key_held(
        &self,
        code: KeyCode,
    ) -> bool {
        self.held_keys.contains(&code)
    }
    pub(crate) fn mouse_button_held(
        &self,
        button: MouseButton,
    ) -> bool {
        self.held_mouse_buttons.contains(&button)
    }
    pub(crate) fn gamepad_button_held_any(
        &self,
        button: GamepadButton,
    ) -> bool {
        self.held_gamepad_buttons.iter().any(|(_, b)| *b == button)
    }
    pub(crate) fn gamepad_button_held(
        &self,
        gamepad: GamepadId,
        button: GamepadButton,
    ) -> bool {
        self.held_gamepad_buttons.contains(&(gamepad, button))
    }
    pub(crate) fn gamepad_axis(
        &self,
        gamepad: GamepadId,
        axis: GamepadAxisKind,
    ) -> f32 {
        self.gamepad_axes.get(&(gamepad, axis)).copied().unwrap_or(0.0)
    }
    pub(crate) fn gamepad_axis_any(
        &self,
        axis: GamepadAxisKind,
    ) -> f32 {
        self.gamepad_axes
            .iter()
            .filter_map(|((_, stored_axis), value)| (*stored_axis == axis).then_some(value.clamp(0.0, 1.0)))
            .max_by(|left, right| left.total_cmp(right))
            .unwrap_or(0.0)
    }
    pub(crate) fn gamepad_connected(
        &self,
        gamepad: GamepadId,
    ) -> bool {
        self.connected_gamepads.contains(&gamepad)
    }
    pub(crate) fn listening_placeholder_active(&self) -> bool {
        self.listening_placeholder_active
    }
    pub(crate) fn raw_transient_placeholder_active(&self) -> bool {
        self.raw_transient_placeholder_active
    }
}
fn set_membership<T: Eq + std::hash::Hash>(
    set: &mut HashSet<T>,
    value: T,
    present: bool,
) {
    if present {
        set.insert(value);
    } else {
        set.remove(&value);
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ButtonSource {
    Key(KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
}
pub use ButtonSource::{Gamepad, Key, Mouse};

impl ButtonSource {
    fn pressed(
        self,
        state: &InputState,
    ) -> bool {
        match self {
            Self::Key(k) => state.key_held(k),
            Self::Mouse(b) => state.mouse_button_held(b),
            Self::Gamepad(b) => state.gamepad_button_held_any(b),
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

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ButtonPattern {
    Press(ButtonSource),
}
impl ButtonPattern {
    pub fn press(source: impl Into<ButtonSource>) -> Self {
        Self::Press(source.into())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum AxisCurve {
    Linear,
    Quadratic,
    Logarithmic,
}
impl AxisCurve {
    fn apply(
        self,
        value: f32,
    ) -> f32 {
        match self {
            Self::Linear => value,
            Self::Quadratic => value.signum() * value.abs().powi(2),
            Self::Logarithmic => value.signum() * (1.0 + 9.0 * value.abs()).ln() / 10.0_f32.ln(),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TriggerOptions {
    dead_zone: f32,
    outer_dead_zone: f32,
    curve: AxisCurve,
    sensitivity: f32,
    clamp: Option<(f32, f32)>,
    threshold: f32,
}
impl Default for TriggerOptions {
    fn default() -> Self {
        Self {
            dead_zone: 0.0,
            outer_dead_zone: 0.0,
            curve: AxisCurve::Linear,
            sensitivity: 1.0,
            clamp: None,
            threshold: 0.01,
        }
    }
}
impl TriggerOptions {
    pub fn dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        validate_trigger_dead_zones(value, self.outer_dead_zone);
        self.dead_zone = value;
        self
    }
    pub fn outer_dead_zone(
        mut self,
        value: f32,
    ) -> Self {
        validate_trigger_dead_zones(self.dead_zone, value);
        self.outer_dead_zone = value;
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
    pub fn clamp(
        mut self,
        range: RangeInclusive<f32>,
    ) -> Self {
        let start = *range.start();
        let end = *range.end();
        assert!(start.is_finite() && end.is_finite() && start <= end);
        self.clamp = Some((start, end));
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
        value: f32,
    ) -> f32 {
        assert!(self.dead_zone + self.outer_dead_zone < 1.0);
        let mut value = value.clamp(0.0, 1.0);
        if value <= self.dead_zone {
            value = 0.0;
        } else if value >= 1.0 - self.outer_dead_zone {
            value = 1.0;
        } else {
            value = (value - self.dead_zone) / (1.0 - self.dead_zone - self.outer_dead_zone);
        }
        value = self.curve.apply(value);
        value *= self.sensitivity;
        if let Some((start, end)) = self.clamp {
            value = value.clamp(start, end);
        }
        value.clamp(0.0, 1.0)
    }
}

fn validate_trigger_dead_zones(
    dead_zone: f32,
    outer_dead_zone: f32,
) {
    assert!(dead_zone.is_finite() && (0.0..=1.0).contains(&dead_zone));
    assert!(outer_dead_zone.is_finite() && (0.0..=1.0).contains(&outer_dead_zone));
    assert!(dead_zone + outer_dead_zone < 1.0);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TriggerSource {
    GamepadTrigger(GamepadTrigger),
    Button(ButtonSource),
}
impl TriggerSource {
    pub fn trigger(trigger: GamepadTrigger) -> Self {
        Self::GamepadTrigger(trigger)
    }
    fn value(
        self,
        state: &InputState,
    ) -> f32 {
        match self {
            Self::GamepadTrigger(trigger) => state.gamepad_axis_any(trigger_axis_kind(trigger)).clamp(0.0, 1.0),
            Self::Button(source) => {
                if source.pressed(state) {
                    1.0
                } else {
                    0.0
                }
            },
        }
    }
}
impl From<GamepadTrigger> for TriggerSource {
    fn from(value: GamepadTrigger) -> Self {
        Self::GamepadTrigger(value)
    }
}
impl From<ButtonSource> for TriggerSource {
    fn from(value: ButtonSource) -> Self {
        Self::Button(value)
    }
}
impl From<KeyCode> for TriggerSource {
    fn from(value: KeyCode) -> Self {
        Self::Button(value.into())
    }
}
impl From<MouseButton> for TriggerSource {
    fn from(value: MouseButton) -> Self {
        Self::Button(value.into())
    }
}
impl From<GamepadButton> for TriggerSource {
    fn from(value: GamepadButton) -> Self {
        Self::Button(value.into())
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TriggerBinding {
    source: TriggerSource,
    value: TriggerOptions,
}
impl TriggerBinding {
    pub fn new(
        source: impl Into<TriggerSource>,
        value: TriggerOptions,
    ) -> Self {
        Self {
            source: source.into(),
            value,
        }
    }
    pub fn source(&self) -> &TriggerSource {
        &self.source
    }
    pub fn value(&self) -> &TriggerOptions {
        &self.value
    }
    fn resolve(
        &self,
        state: &InputState,
    ) -> f32 {
        self.value.process(self.source.value(state))
    }
}
impl From<TriggerSource> for TriggerBinding {
    fn from(value: TriggerSource) -> Self {
        Self::new(value, TriggerOptions::default())
    }
}
impl From<GamepadTrigger> for TriggerBinding {
    fn from(value: GamepadTrigger) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<ButtonSource> for TriggerBinding {
    fn from(value: ButtonSource) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<KeyCode> for TriggerBinding {
    fn from(value: KeyCode) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<MouseButton> for TriggerBinding {
    fn from(value: MouseButton) -> Self {
        Self::from(TriggerSource::from(value))
    }
}
impl From<GamepadButton> for TriggerBinding {
    fn from(value: GamepadButton) -> Self {
        Self::from(TriggerSource::from(value))
    }
}

fn trigger_axis_kind(trigger: GamepadTrigger) -> GamepadAxisKind {
    match trigger {
        GamepadTrigger::Left => GamepadAxisKind::LeftTrigger,
        GamepadTrigger::Right => GamepadAxisKind::RightTrigger,
        GamepadTrigger::Other(id) => GamepadAxisKind::Other(id),
    }
}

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

struct PendingTransition<A> {
    action: A,
    phase: Phase,
    timestamp: Option<Duration>,
}

pub struct InputMap<A: InputActions> {
    storage: A::Storage,
    buttons: Vec<ButtonActionConfig<A>>,
    triggers: Vec<TriggerActionConfig<A>>,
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
        self.queue_transitions(state, Some(event.timestamp));
        self.resolve_triggers(state);
    }
    pub fn sync(
        &mut self,
        state: &InputState,
    ) {
        self.queue_transitions(state, None);
        self.resolve_triggers(state);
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
        _dt: Duration,
    ) {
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
                    threshold = binding.value.threshold_value();
                }
            }
            cfg.current = resolved;
            if resolved != 0.0 {
                cfg.threshold = threshold;
            }
        }
    }
}

pub struct MapBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
}
impl<'a, A: InputActions> MapBuilder<'a, A> {
    pub fn button(
        &mut self,
        action: A,
    ) -> ButtonActionBuilder<'_, A> {
        ButtonActionBuilder { map: self.map, action }
    }
    pub fn trigger(
        &mut self,
        action: A,
    ) -> TriggerActionBuilder<'_, A> {
        TriggerActionBuilder { map: self.map, action }
    }
}

pub struct ButtonActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> ButtonActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<ButtonBinding>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .buttons
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(binding.into());
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .buttons
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .buttons
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}

pub struct TriggerActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> TriggerActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<TriggerBinding>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .triggers
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(binding.into());
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .triggers
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .triggers
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}
fn same_action<A: InputActions>(
    left: A,
    right: A,
) -> bool {
    std::mem::discriminant(&left) == std::mem::discriminant(&right)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(kind: InputEventKind) -> InputEvent {
        InputEvent {
            kind,
            timestamp: Duration::ZERO,
        }
    }
    #[test]
    fn handle_records_key_events() {
        let mut state = InputState::new();
        state.handle(&event(InputEventKind::Key {
            code: KeyCode::A,
            pressed: true,
        }));
        assert!(state.key_held(KeyCode::A));
        state.handle(&event(InputEventKind::Key {
            code: KeyCode::A,
            pressed: false,
        }));
        assert!(!state.key_held(KeyCode::A));
    }
    #[test]
    fn handle_records_mouse_button_events() {
        let mut state = InputState::new();
        state.handle(&event(InputEventKind::MouseButton {
            button: MouseButton::Left,
            pressed: true,
        }));
        assert!(state.mouse_button_held(MouseButton::Left));
        state.handle(&event(InputEventKind::MouseButton {
            button: MouseButton::Left,
            pressed: false,
        }));
        assert!(!state.mouse_button_held(MouseButton::Left));
    }
    #[test]
    fn handle_records_gamepad_button_events() {
        let mut state = InputState::new();
        let gamepad = GamepadId(7);
        state.handle(&event(InputEventKind::GamepadButton {
            gamepad,
            button: GamepadButton::South,
            pressed: true,
        }));
        assert!(state.gamepad_button_held(gamepad, GamepadButton::South));
        state.handle(&event(InputEventKind::GamepadButton {
            gamepad,
            button: GamepadButton::South,
            pressed: false,
        }));
        assert!(!state.gamepad_button_held(gamepad, GamepadButton::South));
    }
    #[test]
    fn handle_records_gamepad_axis_events() {
        let mut state = InputState::new();
        let gamepad = GamepadId(1);
        state.handle(&event(InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftStickX,
            value: 0.75,
        }));
        assert_eq!(state.gamepad_axis(gamepad, GamepadAxisKind::LeftStickX), 0.75);
        assert_eq!(state.gamepad_axis(gamepad, GamepadAxisKind::RightStickX), 0.0);
    }
    #[test]
    fn reset_clears_held_physical_state_and_transient_placeholders() {
        let mut state = InputState::new();
        state.listening_placeholder_active = true;
        state.raw_transient_placeholder_active = true;
        let gamepad = GamepadId(2);
        state.handle(&event(InputEventKind::Key {
            code: KeyCode::W,
            pressed: true,
        }));
        state.handle(&event(InputEventKind::MouseButton {
            button: MouseButton::Right,
            pressed: true,
        }));
        state.handle(&event(InputEventKind::GamepadConnected { gamepad }));
        state.handle(&event(InputEventKind::GamepadButton {
            gamepad,
            button: GamepadButton::East,
            pressed: true,
        }));
        state.handle(&event(InputEventKind::GamepadAxis {
            gamepad,
            axis: GamepadAxisKind::LeftTrigger,
            value: 1.0,
        }));
        state.handle(&event(InputEventKind::MouseMotion { dx: 3.0, dy: 4.0 }));
        state.handle(&event(InputEventKind::Scroll { dx: 5.0, dy: 6.0 }));
        state.reset();
        assert!(!state.key_held(KeyCode::W));
        assert!(!state.mouse_button_held(MouseButton::Right));
        assert!(state.gamepad_connected(gamepad));
        assert!(!state.gamepad_button_held(gamepad, GamepadButton::East));
        assert_eq!(state.gamepad_axis(gamepad, GamepadAxisKind::LeftTrigger), 0.0);
        assert!(!state.listening_placeholder_active());
        assert!(!state.raw_transient_placeholder_active());
    }
    #[test]
    fn gamepad_disconnected_clears_buttons_and_axes_for_that_gamepad_only() {
        let mut state = InputState::new();
        let disconnected = GamepadId(1);
        let retained = GamepadId(2);
        state.handle(&event(InputEventKind::GamepadConnected { gamepad: disconnected }));
        state.handle(&event(InputEventKind::GamepadConnected { gamepad: retained }));
        state.handle(&event(InputEventKind::GamepadButton {
            gamepad: disconnected,
            button: GamepadButton::South,
            pressed: true,
        }));
        state.handle(&event(InputEventKind::GamepadButton {
            gamepad: retained,
            button: GamepadButton::South,
            pressed: true,
        }));
        state.handle(&event(InputEventKind::GamepadAxis {
            gamepad: disconnected,
            axis: GamepadAxisKind::LeftStickX,
            value: 0.5,
        }));
        state.handle(&event(InputEventKind::GamepadAxis {
            gamepad: retained,
            axis: GamepadAxisKind::LeftStickX,
            value: -0.5,
        }));
        state.handle(&event(InputEventKind::GamepadDisconnected { gamepad: disconnected }));
        assert!(!state.gamepad_connected(disconnected));
        assert!(!state.gamepad_button_held(disconnected, GamepadButton::South));
        assert_eq!(state.gamepad_axis(disconnected, GamepadAxisKind::LeftStickX), 0.0);
        assert!(state.gamepad_connected(retained));
        assert!(state.gamepad_button_held(retained, GamepadButton::South));
        assert_eq!(state.gamepad_axis(retained, GamepadAxisKind::LeftStickX), -0.5);
    }
    #[test]
    fn gamepad_id_supports_hash_key_derives() {
        fn assert_traits<T: Copy + Clone + std::hash::Hash + Eq + PartialEq + std::fmt::Debug>() {}
        assert_traits::<GamepadId>();
        let mut owners = HashMap::new();
        owners.insert(GamepadId(42), "player-one");
        assert_eq!(owners.get(&GamepadId(42)), Some(&"player-one"));
    }
}
