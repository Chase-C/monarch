//! Input handling for the Sponza prototype.

use std::collections::HashSet;
use winit::event::{ElementState, KeyEvent, MouseButton};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Tracks the current state of keyboard and mouse input.
pub struct InputState {
    /// Currently held keys.
    held_keys: HashSet<KeyCode>,
    /// Accumulated mouse movement since last frame.
    mouse_delta: (f64, f64),
    /// Last known cursor position.
    last_cursor_pos: Option<(f64, f64)>,
    /// Whether the cursor is captured for mouse look.
    cursor_captured: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self::new()
    }
}

impl InputState {
    pub fn new() -> Self {
        Self {
            held_keys: HashSet::new(),
            mouse_delta: (0.0, 0.0),
            last_cursor_pos: None,
            cursor_captured: false,
        }
    }

    /// Process a keyboard event.
    pub fn handle_keyboard(&mut self, event: &KeyEvent) {
        if let PhysicalKey::Code(key_code) = event.physical_key {
            match event.state {
                ElementState::Pressed => {
                    self.held_keys.insert(key_code);
                }
                ElementState::Released => {
                    self.held_keys.remove(&key_code);
                }
            }
        }
    }

    /// Process cursor movement. Returns true if cursor is captured.
    pub fn handle_cursor_moved(&mut self, x: f64, y: f64) -> bool {
        if self.cursor_captured {
            if let Some((last_x, last_y)) = self.last_cursor_pos {
                self.mouse_delta.0 += x - last_x;
                self.mouse_delta.1 += y - last_y;
            }
        }
        self.last_cursor_pos = Some((x, y));
        self.cursor_captured
    }

    /// Process mouse button events. Returns true if capture state changed.
    pub fn handle_mouse_button(&mut self, button: MouseButton, state: ElementState) -> bool {
        if button == MouseButton::Left && state == ElementState::Pressed {
            self.cursor_captured = !self.cursor_captured;
            return true;
        }
        false
    }

    /// Check if a key is currently held.
    pub fn is_key_held(&self, key: KeyCode) -> bool {
        self.held_keys.contains(&key)
    }

    /// Get and reset the accumulated mouse delta.
    pub fn take_mouse_delta(&mut self) -> (f64, f64) {
        let delta = self.mouse_delta;
        self.mouse_delta = (0.0, 0.0);
        delta
    }

    /// Whether the cursor is currently captured for mouse look.
    pub fn is_cursor_captured(&self) -> bool {
        self.cursor_captured
    }

    /// Check if escape was pressed (for releasing cursor).
    pub fn escape_pressed(&self) -> bool {
        self.held_keys.contains(&KeyCode::Escape)
    }

    /// Release the cursor capture.
    pub fn release_cursor(&mut self) {
        self.cursor_captured = false;
    }
}
