use std::collections::{HashMap, HashSet};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct InputEvent {
    pub kind: InputEventKind,
    pub timestamp: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputEventKind {
    Key { code: KeyCode, pressed: bool },
    MouseButton { button: MouseButton, pressed: bool },
    MouseMotion { dx: f32, dy: f32 },
    Scroll { dx: f32, dy: f32 },
    GamepadButton { gamepad: GamepadId, button: GamepadButton, pressed: bool },
    GamepadAxis { gamepad: GamepadId, axis: GamepadAxisKind, value: f32 },
    GamepadConnected { gamepad: GamepadId },
    GamepadDisconnected { gamepad: GamepadId },
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KeyCode {
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    Space, Enter, Escape, Tab, Backspace,
    ShiftLeft, ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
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

    fn translate(&self, event: &Self::Event) -> Option<InputEvent>;
}

#[derive(Debug, Default)]
pub struct InputState {
    held_keys: HashSet<KeyCode>,
    held_mouse_buttons: HashSet<MouseButton>,
    held_gamepad_buttons: HashSet<(GamepadId, GamepadButton)>,
    gamepad_axes: HashMap<(GamepadId, GamepadAxisKind), f32>,
    connected_gamepads: HashSet<GamepadId>,
    mouse_delta: (f32, f32),
    scroll_delta: (f32, f32),
    listening_placeholder_active: bool,
    raw_transient_placeholder_active: bool,
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle(&mut self, event: &InputEvent) {
        match event.kind {
            InputEventKind::Key { code, pressed } => set_membership(&mut self.held_keys, code, pressed),
            InputEventKind::MouseButton { button, pressed } => {
                set_membership(&mut self.held_mouse_buttons, button, pressed);
            }
            InputEventKind::MouseMotion { dx, dy } => {
                self.mouse_delta.0 += dx;
                self.mouse_delta.1 += dy;
            }
            InputEventKind::Scroll { dx, dy } => {
                self.scroll_delta.0 += dx;
                self.scroll_delta.1 += dy;
            }
            InputEventKind::GamepadButton { gamepad, button, pressed } => {
                set_membership(&mut self.held_gamepad_buttons, (gamepad, button), pressed);
            }
            InputEventKind::GamepadAxis { gamepad, axis, value } => {
                self.gamepad_axes.insert((gamepad, axis), value);
            }
            InputEventKind::GamepadConnected { gamepad } => {
                self.connected_gamepads.insert(gamepad);
            }
            InputEventKind::GamepadDisconnected { gamepad } => {
                self.connected_gamepads.remove(&gamepad);
                self.held_gamepad_buttons.retain(|(id, _)| *id != gamepad);
                self.gamepad_axes.retain(|(id, _), _| *id != gamepad);
            }
        }
    }

    pub fn reset(&mut self) {
        self.held_keys.clear();
        self.held_mouse_buttons.clear();
        self.held_gamepad_buttons.clear();
        self.gamepad_axes.clear();
        self.connected_gamepads.clear();
        self.mouse_delta = (0.0, 0.0);
        self.scroll_delta = (0.0, 0.0);
        self.listening_placeholder_active = false;
        self.raw_transient_placeholder_active = false;
    }

    #[allow(dead_code)]
    pub(crate) fn key_held(&self, code: KeyCode) -> bool {
        self.held_keys.contains(&code)
    }

    #[allow(dead_code)]
    pub(crate) fn mouse_button_held(&self, button: MouseButton) -> bool {
        self.held_mouse_buttons.contains(&button)
    }

    #[allow(dead_code)]
    pub(crate) fn gamepad_button_held(&self, gamepad: GamepadId, button: GamepadButton) -> bool {
        self.held_gamepad_buttons.contains(&(gamepad, button))
    }

    #[allow(dead_code)]
    pub(crate) fn gamepad_axis(&self, gamepad: GamepadId, axis: GamepadAxisKind) -> f32 {
        self.gamepad_axes.get(&(gamepad, axis)).copied().unwrap_or(0.0)
    }

    #[allow(dead_code)]
    pub(crate) fn mouse_delta(&self) -> (f32, f32) {
        self.mouse_delta
    }

    #[allow(dead_code)]
    pub(crate) fn scroll_delta(&self) -> (f32, f32) {
        self.scroll_delta
    }

    #[allow(dead_code)]
    pub(crate) fn gamepad_connected(&self, gamepad: GamepadId) -> bool {
        self.connected_gamepads.contains(&gamepad)
    }

    #[allow(dead_code)]
    pub(crate) fn listening_placeholder_active(&self) -> bool {
        self.listening_placeholder_active
    }

    #[allow(dead_code)]
    pub(crate) fn raw_transient_placeholder_active(&self) -> bool {
        self.raw_transient_placeholder_active
    }
}

fn set_membership<T: Eq + std::hash::Hash>(set: &mut HashSet<T>, value: T, present: bool) {
    if present {
        set.insert(value);
    } else {
        set.remove(&value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: InputEventKind) -> InputEvent {
        InputEvent { kind, timestamp: Duration::ZERO }
    }

    #[test]
    fn handle_records_key_events() {
        let mut state = InputState::new();

        state.handle(&event(InputEventKind::Key { code: KeyCode::A, pressed: true }));
        assert!(state.key_held(KeyCode::A));

        state.handle(&event(InputEventKind::Key { code: KeyCode::A, pressed: false }));
        assert!(!state.key_held(KeyCode::A));
    }

    #[test]
    fn handle_records_mouse_button_events() {
        let mut state = InputState::new();

        state.handle(&event(InputEventKind::MouseButton { button: MouseButton::Left, pressed: true }));
        assert!(state.mouse_button_held(MouseButton::Left));

        state.handle(&event(InputEventKind::MouseButton { button: MouseButton::Left, pressed: false }));
        assert!(!state.mouse_button_held(MouseButton::Left));
    }

    #[test]
    fn handle_records_gamepad_button_events() {
        let mut state = InputState::new();
        let gamepad = GamepadId(7);

        state.handle(&event(InputEventKind::GamepadButton { gamepad, button: GamepadButton::South, pressed: true }));
        assert!(state.gamepad_button_held(gamepad, GamepadButton::South));

        state.handle(&event(InputEventKind::GamepadButton { gamepad, button: GamepadButton::South, pressed: false }));
        assert!(!state.gamepad_button_held(gamepad, GamepadButton::South));
    }

    #[test]
    fn handle_records_gamepad_axis_events() {
        let mut state = InputState::new();
        let gamepad = GamepadId(1);

        state.handle(&event(InputEventKind::GamepadAxis { gamepad, axis: GamepadAxisKind::LeftStickX, value: 0.75 }));

        assert_eq!(state.gamepad_axis(gamepad, GamepadAxisKind::LeftStickX), 0.75);
        assert_eq!(state.gamepad_axis(gamepad, GamepadAxisKind::RightStickX), 0.0);
    }

    #[test]
    fn handle_accumulates_mouse_motion_and_scroll_events() {
        let mut state = InputState::new();

        state.handle(&event(InputEventKind::MouseMotion { dx: 2.0, dy: -1.0 }));
        state.handle(&event(InputEventKind::MouseMotion { dx: 0.5, dy: 3.0 }));
        state.handle(&event(InputEventKind::Scroll { dx: 1.0, dy: -4.0 }));
        state.handle(&event(InputEventKind::Scroll { dx: -0.25, dy: 1.5 }));

        assert_eq!(state.mouse_delta(), (2.5, 2.0));
        assert_eq!(state.scroll_delta(), (0.75, -2.5));
    }

    #[test]
    fn reset_clears_held_physical_state_and_transient_placeholders() {
        let mut state = InputState::new();
        state.listening_placeholder_active = true;
        state.raw_transient_placeholder_active = true;
        let gamepad = GamepadId(2);

        state.handle(&event(InputEventKind::Key { code: KeyCode::W, pressed: true }));
        state.handle(&event(InputEventKind::MouseButton { button: MouseButton::Right, pressed: true }));
        state.handle(&event(InputEventKind::GamepadConnected { gamepad }));
        state.handle(&event(InputEventKind::GamepadButton { gamepad, button: GamepadButton::East, pressed: true }));
        state.handle(&event(InputEventKind::GamepadAxis { gamepad, axis: GamepadAxisKind::LeftTrigger, value: 1.0 }));
        state.handle(&event(InputEventKind::MouseMotion { dx: 3.0, dy: 4.0 }));
        state.handle(&event(InputEventKind::Scroll { dx: 5.0, dy: 6.0 }));

        state.reset();

        assert!(!state.key_held(KeyCode::W));
        assert!(!state.mouse_button_held(MouseButton::Right));
        assert!(!state.gamepad_connected(gamepad));
        assert!(!state.gamepad_button_held(gamepad, GamepadButton::East));
        assert_eq!(state.gamepad_axis(gamepad, GamepadAxisKind::LeftTrigger), 0.0);
        assert_eq!(state.mouse_delta(), (0.0, 0.0));
        assert_eq!(state.scroll_delta(), (0.0, 0.0));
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
        state.handle(&event(InputEventKind::GamepadButton { gamepad: disconnected, button: GamepadButton::South, pressed: true }));
        state.handle(&event(InputEventKind::GamepadButton { gamepad: retained, button: GamepadButton::South, pressed: true }));
        state.handle(&event(InputEventKind::GamepadAxis { gamepad: disconnected, axis: GamepadAxisKind::LeftStickX, value: 0.5 }));
        state.handle(&event(InputEventKind::GamepadAxis { gamepad: retained, axis: GamepadAxisKind::LeftStickX, value: -0.5 }));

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
