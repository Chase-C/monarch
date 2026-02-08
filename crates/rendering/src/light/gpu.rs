//! GPU representation types for lights.

use super::desc::{DirectionalLightDesc, LightDesc, LightingDesc, PointLightDesc, SpotLightDesc};

pub(crate) const MAX_LIGHTS: usize = 8;

/// Light type discriminant for GPU.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LightType {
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
pub(crate) struct GpuLight {
    position: [f32; 3],
    light_type: u32,
    direction: [f32; 3],
    inv_radius: f32,
    color: [f32; 3],
    intensity: f32,
    spot_scale: f32,
    spot_offset: f32,
}

impl Default for GpuLight {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            light_type: LightType::Directional as u32,
            direction: [0.0, -1.0, 0.0],
            inv_radius: 0.1,
            color: [1.0, 1.0, 1.0],
            intensity: 0.0,
            spot_scale: 1.0,
            spot_offset: 0.0,
        }
    }
}

impl GpuLight {
    fn from_directional(desc: &DirectionalLightDesc) -> Self {
        let d = desc.direction;
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let direction = if len > 0.0 {
            [d[0] / len, d[1] / len, d[2] / len]
        } else {
            [0.0, -1.0, 0.0]
        };

        Self {
            position: [0.0, 0.0, 0.0],
            light_type: LightType::Directional as u32,
            direction,
            inv_radius: 0.0,
            color: desc.color,
            intensity: desc.intensity,
            spot_scale: 1.0,
            spot_offset: 0.0,
        }
    }

    fn from_point(desc: &PointLightDesc) -> Self {
        let inv_radius = if desc.radius > 0.0 {
            1.0 / desc.radius
        } else {
            1.0
        };

        Self {
            position: desc.position,
            light_type: LightType::Point as u32,
            direction: [0.0, 0.0, 0.0],
            inv_radius,
            color: desc.color,
            intensity: desc.intensity,
            spot_scale: 1.0,
            spot_offset: 0.0,
        }
    }

    fn from_spot(desc: &SpotLightDesc) -> Self {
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
        }
    }

    fn from_desc(desc: &LightDesc) -> Self {
        match desc {
            LightDesc::Directional(d) => Self::from_directional(d),
            LightDesc::Point(p) => Self::from_point(p),
            LightDesc::Spot(s) => Self::from_spot(s),
        }
    }
}

/// Complete light array for GPU storage buffer.
///
/// 544 bytes total, std140 layout.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct GpuLightArray {
    lights: [GpuLight; MAX_LIGHTS],
    ambient_color: [f32; 3],
    ambient_intensity: f32,
    light_count: u32,
}

impl Default for GpuLightArray {
    fn default() -> Self {
        Self {
            lights: [GpuLight::default(); MAX_LIGHTS],
            ambient_color: [1.0, 1.0, 1.0],
            ambient_intensity: 0.03,
            light_count: 0,
        }
    }
}

impl GpuLightArray {
    pub(crate) fn from_desc(desc: &LightingDesc<'_>) -> Self {
        let mut result = Self::default();
        let count = desc.lights.len().min(MAX_LIGHTS);
        for (i, light) in desc.lights.iter().take(count).enumerate() {
            result.lights[i] = GpuLight::from_desc(light);
        }
        result.light_count = count as u32;
        result.ambient_color = desc.ambient.color;
        result.ambient_intensity = desc.ambient.intensity;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gpu_light_size() {
        assert_eq!(std::mem::size_of::<GpuLight>(), 64);
    }

    #[test]
    fn test_gpu_light_array_size() {
        assert_eq!(std::mem::size_of::<GpuLightArray>(), 544);
    }

    #[test]
    fn test_spot_precompute() {
        let desc = SpotLightDesc {
            inner_angle: 0.2618, // ~15 degrees
            outer_angle: 0.5236, // ~30 degrees
            ..Default::default()
        };

        let gpu = GpuLight::from_spot(&desc);

        // cos(15deg) ~ 0.9659, cos(30deg) ~ 0.8660
        // scale = 1 / (0.9659 - 0.8660) ~ 10.0
        // offset = -0.8660 * 10.0 ~ -8.66
        assert!(gpu.spot_scale > 9.0 && gpu.spot_scale < 11.0);
        assert!(gpu.spot_offset < -8.0 && gpu.spot_offset > -10.0);
    }
}
