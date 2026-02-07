//! Fly camera controller for the Sponza prototype.

use glam::{Mat4, Vec3};
use winit::keyboard::KeyCode;

use crate::input::InputState;

/// A first-person fly camera with WASD movement and mouse look.
pub struct FlyCamera {
    /// Camera position in world space.
    pub position: Vec3,
    /// Yaw angle in radians (rotation around Y axis).
    pub yaw: f32,
    /// Pitch angle in radians (rotation around X axis).
    pub pitch: f32,
    /// Movement speed in units per second.
    pub speed: f32,
    /// Mouse sensitivity.
    pub sensitivity: f32,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    /// Aspect ratio (width / height).
    pub aspect_ratio: f32,
    /// Near clipping plane.
    pub near: f32,
    /// Far clipping plane.
    pub far: f32,
}

impl Default for FlyCamera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 2.0, 5.0),
            yaw: -std::f32::consts::FRAC_PI_2, // Looking toward -Z
            pitch: 0.0,
            speed: 5.0,
            sensitivity: 0.002,
            fov_y: std::f32::consts::FRAC_PI_4, // 45 degrees
            aspect_ratio: 16.0 / 9.0,
            near: 0.1,
            far: 1000.0,
        }
    }
}

impl FlyCamera {
    /// Create a new fly camera at the given position.
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            ..Default::default()
        }
    }

    /// Update the camera based on input state and delta time.
    pub fn update(&mut self, input: &mut InputState, dt: f32) {
        // Handle mouse look
        if input.is_cursor_captured() {
            let (dx, dy) = input.take_mouse_delta();
            self.yaw += dx as f32 * self.sensitivity;
            self.pitch -= dy as f32 * self.sensitivity;

            // Clamp pitch to prevent camera flipping
            self.pitch = self.pitch.clamp(
                -std::f32::consts::FRAC_PI_2 + 0.01,
                std::f32::consts::FRAC_PI_2 - 0.01,
            );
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
            self.position += velocity;
        }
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

    /// Get the view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        let target = self.position + self.forward();
        Mat4::look_at_rh(self.position, target, Vec3::Y)
    }

    /// Get the projection matrix.
    pub fn projection_matrix(&self) -> Mat4 {
        let mut proj = Mat4::perspective_rh(self.fov_y, self.aspect_ratio, self.near, self.far);
        proj.y_axis.y *= -1.0; // Flip Y for Vulkan's coordinate system
        proj
    }

    /// Get the combined view-projection matrix.
    pub fn view_projection(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }

    /// Update aspect ratio (call on window resize).
    pub fn set_aspect_ratio(&mut self, width: u32, height: u32) {
        if height > 0 {
            self.aspect_ratio = width as f32 / height as f32;
        }
    }
}
