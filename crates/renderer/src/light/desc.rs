//! Light descriptor types for defining scene lighting.
//!
//! These descriptors define lights in a physically-based manner following
//! Google Filament's lighting model.

use monarch_builder_macro::ChainableBuilder;

/// Directional light descriptor (sun, moon).
///
/// Models parallel light rays from infinitely far away. No position,
/// no attenuation - only direction matters.
///
/// # Example
///
/// ```ignore
/// let sun = DirectionalLightDesc::default()
///     .direction([0.0, -1.0, -0.5])  // Pointing down and forward
///     .color([1.0, 0.98, 0.95])      // Warm white
///     .intensity(100_000.0);          // Bright sunlight in lux
/// ```
#[derive(Debug, Clone, Copy, ChainableBuilder)]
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
/// let lamp = PointLightDesc::default()
///     .position([5.0, 2.0, 0.0])
///     .color([1.0, 0.9, 0.7])     // Warm incandescent
///     .intensity(800.0)           // ~60W bulb in candela
///     .radius(10.0);              // 10 meter influence
/// ```
#[derive(Debug, Clone, Copy, ChainableBuilder)]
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
/// let spotlight = SpotLightDesc::default()
///     .position([0.0, 5.0, 0.0])
///     .direction([0.0, -1.0, 0.0])  // Pointing down
///     .color([1.0, 1.0, 1.0])
///     .intensity(10_000.0)
///     .radius(20.0)
///     .inner_angle(15.0_f32.to_radians())   // 15° inner cone
///     .outer_angle(30.0_f32.to_radians());  // 30° outer cone
/// ```
#[derive(Debug, Clone, Copy, ChainableBuilder)]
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
#[derive(Debug, Clone, Copy, ChainableBuilder)]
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
///
/// # Example
///
/// ```ignore
/// let sun = DirectionalLightDesc::default()
///     .direction([-0.5, -1.0, -0.3])
///     .intensity(80_000.0);
///
/// let fill = PointLightDesc::default()
///     .position([2.0, 1.0, 3.0])
///     .intensity(500.0);
///
/// let lights = [sun.into(), fill.into()];
///
/// frame.set_lighting(&LightingDesc {
///     lights: &lights,
///     ambient: AmbientLightDesc::default(),
/// })?;
/// ```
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
    pub fn ambient(mut self, ambient: AmbientLightDesc) -> Self {
        self.ambient = ambient;
        self
    }
}
