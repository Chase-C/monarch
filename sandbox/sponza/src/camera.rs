//! Fly camera controller for the Sponza prototype.

use glam::{Mat4, Vec3};
use winit::keyboard::KeyCode;

use monarch_rendering::Camera;

use crate::input::InputState;

/// A first-person fly camera with WASD movement and mouse look.
///
/// Wraps a `monarch_rendering::Camera` for GPU buffer management
/// while providing input-driven camera control.
pub struct FlyCamera {
    /// The underlying rendering camera (manages GPU data).
    pub camera: Camera,
    /// Yaw angle in radians (rotation around Y axis).
    pub yaw: f32,
    /// Pitch angle in radians (rotation around X axis).
    pub pitch: f32,
    /// Movement speed in units per second.
    pub speed: f32,
    /// Mouse sensitivity.
    pub sensitivity: f32,
}

impl FlyCamera {
    /// Create a new fly camera at the given position.
    pub fn new(position: Vec3) -> Self {
        let yaw = -std::f32::consts::FRAC_PI_2; // Looking toward -Z
        let pitch = 0.0_f32;

        let forward = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos()).normalize();
        let target = position + forward;
        let view = Mat4::look_at_rh(position, target, Vec3::Y);

        let camera = Camera::perspective(
            std::f32::consts::FRAC_PI_4, // 45 degrees
            16.0 / 9.0,
            0.1,
            1000.0,
        )
        .with_y_flip()
        .with_view(view)
        .with_position(position);

        Self {
            camera,
            yaw,
            pitch,
            speed: 5.0,
            sensitivity: 0.002,
        }
    }

    /// Update the camera based on input state and delta time.
    pub fn update(
        &mut self,
        input: &mut InputState,
        dt: f32,
    ) {
        // Handle mouse look
        if input.is_cursor_captured() {
            let (dx, dy) = input.take_mouse_delta();
            self.yaw += dx as f32 * self.sensitivity;
            self.pitch -= dy as f32 * self.sensitivity;

            // Clamp pitch to prevent camera flipping
            self.pitch = self
                .pitch
                .clamp(-std::f32::consts::FRAC_PI_2 + 0.01, std::f32::consts::FRAC_PI_2 - 0.01);
        }

        // Calculate forward and right vectors
        let forward = self.forward();
        let right = self.right();
        let up = Vec3::Y;

        // Handle WASD movement
        let mut velocity = Vec3::ZERO;

        if input.is_key_held(KeyCode::KeyW) {
            velocity += forward;
        }
        if input.is_key_held(KeyCode::KeyS) {
            velocity -= forward;
        }
        if input.is_key_held(KeyCode::KeyA) {
            velocity -= right;
        }
        if input.is_key_held(KeyCode::KeyD) {
            velocity += right;
        }
        if input.is_key_held(KeyCode::Space) {
            velocity += up;
        }
        if input.is_key_held(KeyCode::ShiftLeft) || input.is_key_held(KeyCode::ControlLeft) {
            velocity -= up;
        }

        // Normalize and apply speed
        if velocity.length_squared() > 0.0 {
            velocity = velocity.normalize() * self.speed * dt;
            self.camera.position += velocity;
        }

        // Update the view matrix from current yaw/pitch/position
        let target = self.camera.position + self.forward();
        self.camera
            .set_view(Mat4::look_at_rh(self.camera.position, target, Vec3::Y));
    }

    /// Get the forward direction vector.
    pub fn forward(&self) -> Vec3 {
        Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize()
    }

    /// Get the right direction vector.
    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize()
    }

    /// Update aspect ratio (call on window resize).
    pub fn set_aspect_ratio(
        &mut self,
        width: u32,
        height: u32,
    ) {
        if height > 0 {
            self.camera.set_aspect_ratio(width as f32 / height as f32);
        }
    }
}
