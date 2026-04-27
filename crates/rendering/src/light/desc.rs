//! Light descriptor types for defining scene lighting.
//!
//! These descriptors define lights in a physically-based manner following
//! Google Filament's lighting model.

use super::gpu::GpuLightArray;
use monarch_gpu::{self as gpu, Buffer, Handle, traits::ResourceManager};

/// Errors from light buffer operations.
#[derive(Debug, thiserror::Error)]
pub enum LightError {
    #[error("Light buffer creation failed: {0}")]
    BufferCreation(String),

    #[error("Light buffer upload failed: {0}")]
    Upload(String),

    #[error("Light GPU address retrieval failed: {0}")]
    GpuAddress(String),
}

/// Directional light descriptor (sun, moon).
///
/// Models parallel light rays from infinitely far away. No position,
/// no attenuation - only direction matters.
///
/// # Example
///
/// ```ignore
/// let sun = DirectionalLightDesc {
///     direction: [0.0, -1.0, -0.5],
///     color: [1.0, 0.98, 0.95],
///     intensity: 100_000.0,
/// };
/// ```
#[derive(Debug, Clone, Copy)]
pub struct DirectionalLightDesc {
    /// Direction the light is pointing (will be normalized).
    /// Default: [0.0, -1.0, 0.0] (pointing straight down)
    pub direction: [f32; 3],
    /// Light color in linear RGB [0..1].
    /// Default: [1.0, 1.0, 1.0] (white)
    pub color: [f32; 3],
    /// Illuminance in lux.
    /// Reference: Clear day sun ~100,000 lux, overcast ~10,000 lux
    /// Default: 1.0
    pub intensity: f32,
}

impl Default for DirectionalLightDesc {
    fn default() -> Self {
        Self {
            direction: [0.0, -1.0, 0.0],
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
        }
    }
}

/// Point light descriptor (light bulbs, candles).
///
/// Emits light equally in all directions from a position.
/// Uses inverse-square falloff with a radius for culling and windowing.
///
/// # Example
///
/// ```ignore
/// let lamp = PointLightDesc {
///     position: [5.0, 2.0, 0.0],
///     color: [1.0, 0.9, 0.7],
///     intensity: 800.0,
///     radius: 10.0,
/// };
/// ```
#[derive(Debug, Clone, Copy)]
pub struct PointLightDesc {
    /// World-space position of the light.
    /// Default: [0.0, 0.0, 0.0]
    pub position: [f32; 3],
    /// Light color in linear RGB [0..1].
    /// Default: [1.0, 1.0, 1.0] (white)
    pub color: [f32; 3],
    /// Luminous intensity in candela.
    /// Reference: 60W bulb ~800 cd, candle ~12 cd
    /// Default: 1.0
    pub intensity: f32,
    /// Maximum influence radius in world units.
    /// Light attenuates to zero at this distance (windowed falloff).
    /// Default: 10.0
    pub radius: f32,
}

impl Default for PointLightDesc {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
            radius: 10.0,
        }
    }
}

/// Spot light descriptor (flashlights, stage lights).
///
/// Point light with a cone restriction. Has an inner cone (full intensity)
/// and outer cone (falloff to zero).
///
/// # Example
///
/// ```ignore
/// let spotlight = SpotLightDesc {
///     position: [0.0, 5.0, 0.0],
///     direction: [0.0, -1.0, 0.0],
///     inner_angle: 15.0_f32.to_radians(),
///     outer_angle: 30.0_f32.to_radians(),
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone, Copy)]
pub struct SpotLightDesc {
    /// World-space position of the light.
    /// Default: [0.0, 0.0, 0.0]
    pub position: [f32; 3],
    /// Direction the light is pointing (will be normalized).
    /// Default: [0.0, -1.0, 0.0] (pointing down)
    pub direction: [f32; 3],
    /// Light color in linear RGB [0..1].
    /// Default: [1.0, 1.0, 1.0] (white)
    pub color: [f32; 3],
    /// Luminous intensity in candela.
    /// Default: 1.0
    pub intensity: f32,
    /// Maximum influence radius in world units.
    /// Default: 10.0
    pub radius: f32,
    /// Inner cone angle in radians (full intensity).
    /// Default: 0.26 (~15 degrees)
    pub inner_angle: f32,
    /// Outer cone angle in radians (falloff to zero).
    /// Must be >= inner_angle.
    /// Default: 0.52 (~30 degrees)
    pub outer_angle: f32,
}

impl Default for SpotLightDesc {
    fn default() -> Self {
        use std::f32::consts::PI;
        Self {
            position: [0.0, 0.0, 0.0],
            direction: [0.0, -1.0, 0.0],
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
            radius: 10.0,
            inner_angle: PI / 12.0, // 15 degrees
            outer_angle: PI / 6.0,  // 30 degrees
        }
    }
}

/// Unified light descriptor enum.
///
/// Allows heterogeneous collections of lights.
#[derive(Debug, Clone, Copy)]
pub enum LightDesc {
    /// Directional light (sun, moon).
    Directional(DirectionalLightDesc),
    /// Point light (bulbs, candles).
    Point(PointLightDesc),
    /// Spot light (flashlights, stage lights).
    Spot(SpotLightDesc),
}

impl From<DirectionalLightDesc> for LightDesc {
    fn from(desc: DirectionalLightDesc) -> Self {
        LightDesc::Directional(desc)
    }
}

impl From<PointLightDesc> for LightDesc {
    fn from(desc: PointLightDesc) -> Self {
        LightDesc::Point(desc)
    }
}

impl From<SpotLightDesc> for LightDesc {
    fn from(desc: SpotLightDesc) -> Self {
        LightDesc::Spot(desc)
    }
}

/// Ambient light descriptor.
///
/// Provides uniform illumination from all directions.
/// Used as a simple approximation of indirect/environmental lighting.
#[derive(Debug, Clone, Copy)]
pub struct AmbientLightDesc {
    /// Ambient color in linear RGB [0..1].
    /// Default: [1.0, 1.0, 1.0] (white)
    pub color: [f32; 3],
    /// Ambient intensity multiplier.
    /// Default: 0.03 (subtle fill light)
    pub intensity: f32,
}

impl Default for AmbientLightDesc {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0],
            intensity: 0.03,
        }
    }
}

/// Complete lighting environment descriptor.
///
/// Describes all lights affecting a frame. Pass to `Frame::set_lighting()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LightingDesc<'a> {
    /// Active lights (maximum 8).
    /// Excess lights beyond the limit will be ignored.
    pub lights: &'a [LightDesc],
    /// Ambient lighting.
    pub ambient: AmbientLightDesc,
}

impl<'a> LightingDesc<'a> {
    /// Create a new lighting descriptor with the given lights.
    pub fn new(lights: &'a [LightDesc]) -> Self {
        Self {
            lights,
            ambient: AmbientLightDesc::default(),
        }
    }

    /// Set the ambient light.
    pub fn ambient(
        mut self,
        ambient: AmbientLightDesc,
    ) -> Self {
        self.ambient = ambient;
        self
    }

    /// Create a storage buffer containing this lighting descriptor's GPU data.
    ///
    /// Returns the buffer handle and its device address for use in push constants.
    pub fn create_buffer(
        &self,
        rm: &mut impl ResourceManager,
    ) -> Result<(Handle<Buffer>, u64), LightError> {
        let gpu_lights = GpuLightArray::from_desc(self);
        let buffer = rm
            .create_buffer(&gpu::BufferDesc {
                debug_name: Some("lights".to_string()),
                size: std::mem::size_of::<GpuLightArray>(),
                usage: gpu::BufferUsage::Storage,
                location: gpu::MemoryLocation::CpuToGpu,
                ..Default::default()
            })
            .map_err(|e| LightError::BufferCreation(e.to_string()))?;
        rm.copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
            slice: std::slice::from_ref(&gpu_lights),
            buffer,
            offset: 0,
        })
        .map_err(|e| LightError::Upload(e.to_string()))?;
        let gpu_ptr = rm
            .buffer_gpu_ptr(buffer)
            .map_err(|e| LightError::GpuAddress(e.to_string()))?;
        Ok((buffer, gpu_ptr))
    }

    /// Re-upload this lighting descriptor's data to an existing buffer.
    pub fn update_buffer(
        &self,
        rm: &impl ResourceManager,
        buffer: Handle<Buffer>,
    ) -> Result<(), LightError> {
        let gpu_lights = GpuLightArray::from_desc(self);
        rm.copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
            slice: std::slice::from_ref(&gpu_lights),
            buffer,
            offset: 0,
        })
        .map_err(|e| LightError::Upload(e.to_string()))
    }
}
