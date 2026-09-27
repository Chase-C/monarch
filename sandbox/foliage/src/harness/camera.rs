use std::collections::HashSet;

use glam::{Mat4, Vec2, Vec3};
use winit::keyboard::KeyCode;

use crate::scene::world::terrain;

pub struct Camera {
    pub eye: Vec3,
    yaw: f32,
    pitch: f32,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            eye: Vec3::new(10.0, 3.8, 24.0),
            yaw: -0.35,
            pitch: -0.28,
        }
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }

    pub fn right(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin())
    }

    pub fn matrix(&self) -> Mat4 {
        let mut projection = Mat4::perspective_rh(55_f32.to_radians(), 1280.0 / 720.0, 0.05, 180.0);
        projection.y_axis.y *= -1.0;
        projection * Mat4::look_to_rh(self.eye, self.forward(), Vec3::Y)
    }

    pub fn update(
        &mut self,
        keys: &HashSet<KeyCode>,
        dt: f32,
    ) {
        let axis = |positive, negative| {
            i32::from(keys.contains(&positive)) as f32 - i32::from(keys.contains(&negative)) as f32
        };
        self.yaw += axis(KeyCode::ArrowRight, KeyCode::ArrowLeft) * dt;
        self.pitch = (self.pitch + axis(KeyCode::ArrowUp, KeyCode::ArrowDown) * dt).clamp(-1.3, 1.2);
        let movement = Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos()) * axis(KeyCode::KeyW, KeyCode::KeyS)
            + self.right() * axis(KeyCode::KeyD, KeyCode::KeyA)
            + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
        let speed = if keys.contains(&KeyCode::ShiftLeft) { 12.0 } else { 4.0 };
        self.eye += movement.normalize_or_zero() * speed * dt;
        self.eye.x = self.eye.x.clamp(-49.0, 49.0);
        self.eye.z = self.eye.z.clamp(-49.0, 49.0);
        self.eye.y = self.eye.y.clamp(terrain(Vec2::new(self.eye.x, self.eye.z)) + 1.1, 20.0);
    }

    pub fn ground_target(&self) -> Option<Vec2> {
        let forward = self.forward();
        for step in 1..=280 {
            let mut hi = step as f32 * 0.5;
            let p = self.eye + forward * hi;
            if p.y > terrain(Vec2::new(p.x, p.z)) {
                continue;
            }
            let mut lo = hi - 0.5;
            for _ in 0..10 {
                let mid = (lo + hi) * 0.5;
                let p = self.eye + forward * mid;
                if p.y > terrain(Vec2::new(p.x, p.z)) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let p = self.eye + forward * hi;
            return (p.x.abs() <= 50.0 && p.z.abs() <= 50.0).then_some(Vec2::new(p.x, p.z));
        }
        None
    }
}
