//! GPU uniform structures for camera, model, and lighting.
//!
//! These structs use std140 layout for Vulkan uniform buffers.
//!
//! # Uniform Buffer Layout (Set 2)
//!
//! | Binding | Struct | Size | Update Frequency |
//! |---------|--------|------|------------------|
//! | 0 | CameraUniforms | 80 bytes | Once per pass |
//! | 1 | LightArrayUniforms | 544 bytes | Once per frame |
//! | 2 | ModelUniforms | 128 bytes | Per draw |

use glam::Mat4;

use super::desc::{DirectionalLightDesc, LightDesc, LightingDesc, PointLightDesc, SpotLightDesc};
use crate::camera::Camera;

/// Camera uniforms for view-projection and camera position.
///
/// 80 bytes, std140 layout. Updated once per render pass.
/// Corresponds to set 2, binding 0 in shaders.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy)]
pub struct CameraUniforms {
    /// View-projection matrix (64 bytes).
    pub view_proj: [[f32; 4]; 4],
    /// Camera position in world space (12 bytes).
    pub camera_pos: [f32; 3],
    /// Padding for std140 alignment (4 bytes).
    pub _pad: f32,
}

impl Default for CameraUniforms {
    fn default() -> Self {
        Self {
            view_proj: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            camera_pos: [0.0, 0.0, 0.0],
            _pad: 0.0,
        }
    }
}

impl CameraUniforms {
    /// Returns the size of this struct in bytes.
    pub const fn size() -> usize {
        std::mem::size_of::<Self>()
    }

    /// Create camera uniforms from a Camera.
    pub fn from_camera(camera: &Camera) -> Self {
        Self {
            view_proj: camera.view_projection().to_cols_array_2d(),
            camera_pos: camera.position.to_array(),
            _pad: 0.0,
        }
    }
}

/// Model uniforms for per-draw transforms.
///
/// 128 bytes, std140 layout. Updated per draw call.
/// Corresponds to set 2, binding 2 in shaders.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy)]
pub struct ModelUniforms {
    /// Model matrix (64 bytes).
    pub model: [[f32; 4]; 4],
    /// Normal matrix - inverse transpose of model (64 bytes).
    pub normal_matrix: [[f32; 4]; 4],
}

impl Default for ModelUniforms {
    fn default() -> Self {
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        Self {
            model: identity,
            normal_matrix: identity,
        }
    }
}

impl ModelUniforms {
    /// Returns the size of this struct in bytes.
    pub const fn size() -> usize {
        std::mem::size_of::<Self>()
    }

    /// Create model uniforms from a transform matrix.
    pub fn from_transform(transform: Mat4) -> Self {
        Self {
            model: transform.to_cols_array_2d(),
            normal_matrix: transform.inverse().transpose().to_cols_array_2d(),
        }
    }
}

/// Maximum number of lights supported per frame.
pub const MAX_LIGHTS: usize = 8;

/// Light type discriminant for GPU.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightType {
    Directional = 0,
    Point = 1,
    Spot = 2,
}

/// Single light in GPU format.
///
/// 64 bytes, std140 aligned. All light types share this struct,
/// with fields unused by certain types set to sensible defaults.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy)]
pub struct GpuLight {
    // vec4: position + type
    pub position: [f32; 3],
    pub light_type: u32,

    // vec4: direction + inv_radius
    pub direction: [f32; 3],
    pub inv_radius: f32,

    // vec4: color + intensity
    pub color: [f32; 3],
    pub intensity: f32,

    // vec4: spot params + padding
    pub spot_scale: f32,
    pub spot_offset: f32,
    pub _pad: [f32; 2],
}

impl Default for GpuLight {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            light_type: LightType::Directional as u32,
            direction: [0.0, -1.0, 0.0],
            inv_radius: 0.1,
            color: [1.0, 1.0, 1.0],
            intensity: 0.0, // Disabled by default
            spot_scale: 1.0,
            spot_offset: 0.0,
            _pad: [0.0, 0.0],
        }
    }
}

impl GpuLight {
    /// Create a GPU light from a directional light descriptor.
    pub fn from_directional(desc: &DirectionalLightDesc) -> Self {
        // Normalize direction
        let d = desc.direction;
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let direction = if len > 0.0 {
            [d[0] / len, d[1] / len, d[2] / len]
        } else {
            [0.0, -1.0, 0.0]
        };

        Self {
            position: [0.0, 0.0, 0.0], // Unused for directional
            light_type: LightType::Directional as u32,
            direction,
            inv_radius: 0.0, // Unused for directional
            color: desc.color,
            intensity: desc.intensity,
            spot_scale: 1.0,
            spot_offset: 0.0,
            _pad: [0.0, 0.0],
        }
    }

    /// Create a GPU light from a point light descriptor.
    pub fn from_point(desc: &PointLightDesc) -> Self {
        let inv_radius = if desc.radius > 0.0 {
            1.0 / desc.radius
        } else {
            1.0
        };

        Self {
            position: desc.position,
            light_type: LightType::Point as u32,
            direction: [0.0, 0.0, 0.0], // Unused for point
            inv_radius,
            color: desc.color,
            intensity: desc.intensity,
            spot_scale: 1.0,
            spot_offset: 0.0,
            _pad: [0.0, 0.0],
        }
    }

    /// Create a GPU light from a spot light descriptor.
    pub fn from_spot(desc: &SpotLightDesc) -> Self {
        // Normalize direction
        let d = desc.direction;
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let direction = if len > 0.0 {
            [d[0] / len, d[1] / len, d[2] / len]
        } else {
            [0.0, -1.0, 0.0]
        };

        let inv_radius = if desc.radius > 0.0 {
            1.0 / desc.radius
        } else {
            1.0
        };

        // Precompute spot attenuation parameters
        let cos_inner = desc.inner_angle.cos();
        let cos_outer = desc.outer_angle.cos();
        let spot_scale = 1.0 / (cos_inner - cos_outer).max(1e-4);
        let spot_offset = -cos_outer * spot_scale;

        Self {
            position: desc.position,
            light_type: LightType::Spot as u32,
            direction,
            inv_radius,
            color: desc.color,
            intensity: desc.intensity,
            spot_scale,
            spot_offset,
            _pad: [0.0, 0.0],
        }
    }

    /// Create a GPU light from a generic light descriptor.
    pub fn from_desc(desc: &LightDesc) -> Self {
        match desc {
            LightDesc::Directional(d) => Self::from_directional(d),
            LightDesc::Point(p) => Self::from_point(p),
            LightDesc::Spot(s) => Self::from_spot(s),
        }
    }
}

/// Complete light array uniform buffer.
///
/// 544 bytes total, std140 layout.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy)]
pub struct LightArrayUniforms {
    /// Active lights (512 bytes).
    pub lights: [GpuLight; MAX_LIGHTS],

    // vec4: ambient color + intensity
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,

    // vec4: light count + padding
    pub light_count: u32,
    pub _pad: [u32; 3],
}

impl Default for LightArrayUniforms {
    fn default() -> Self {
        Self {
            lights: [GpuLight::default(); MAX_LIGHTS],
            ambient_color: [1.0, 1.0, 1.0],
            ambient_intensity: 0.03,
            light_count: 0,
            _pad: [0, 0, 0],
        }
    }
}

impl LightArrayUniforms {
    /// Create light uniforms from a lighting descriptor.
    pub fn from_desc(desc: &LightingDesc<'_>) -> Self {
        let mut uniforms = Self::default();

        // Copy lights (up to MAX_LIGHTS)
        let count = desc.lights.len().min(MAX_LIGHTS);
        for (i, light) in desc.lights.iter().take(count).enumerate() {
            uniforms.lights[i] = GpuLight::from_desc(light);
        }

        uniforms.light_count = count as u32;
        uniforms.ambient_color = desc.ambient.color;
        uniforms.ambient_intensity = desc.ambient.intensity;

        uniforms
    }

    /// Returns the size of this struct in bytes.
    pub const fn size() -> usize {
        std::mem::size_of::<Self>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_uniforms_size() {
        // view_proj (64 bytes) + camera_pos (12 bytes) + pad (4 bytes) = 80 bytes
        assert_eq!(std::mem::size_of::<CameraUniforms>(), 80);
    }

    #[test]
    fn test_model_uniforms_size() {
        // model (64 bytes) + normal_matrix (64 bytes) = 128 bytes
        assert_eq!(std::mem::size_of::<ModelUniforms>(), 128);
    }

    #[test]
    fn test_gpu_light_size() {
        assert_eq!(std::mem::size_of::<GpuLight>(), 64);
    }

    #[test]
    fn test_light_array_uniforms_size() {
        // 8 lights * 64 bytes = 512 bytes
        // + ambient (16 bytes) + count (16 bytes) = 544 bytes
        assert_eq!(std::mem::size_of::<LightArrayUniforms>(), 544);
    }

    #[test]
    fn test_spot_precompute() {
        let desc = SpotLightDesc {
            inner_angle: 0.2618, // ~15 degrees
            outer_angle: 0.5236, // ~30 degrees
            ..Default::default()
        };

        let gpu = GpuLight::from_spot(&desc);

        // cos(15°) ≈ 0.9659, cos(30°) ≈ 0.8660
        // scale = 1 / (0.9659 - 0.8660) ≈ 10.0
        // offset = -0.8660 * 10.0 ≈ -8.66
        assert!(gpu.spot_scale > 9.0 && gpu.spot_scale < 11.0);
        assert!(gpu.spot_offset < -8.0 && gpu.spot_offset > -10.0);
    }
}
