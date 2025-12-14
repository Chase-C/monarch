//! PBR material descriptors following Google Filament's parameterization.
//!
//! This module provides material descriptor types that describe surface properties for
//! physically-based rendering. These are pure data types - to use them for rendering,
//! compile them via [`Renderer::create_material()`](crate::Renderer::create_material).
//!
//! # Material Models
//!
//! - [`StandardMaterialDesc`]: Core PBR model for most surfaces (metal, plastic, wood, etc.)
//! - [`ClearCoatMaterialDesc`]: Standard + clear coat layer (car paint, lacquered surfaces)
//! - [`AnisotropicMaterialDesc`]: Standard + directional roughness (brushed metal, hair)
//! - [`ClothMaterialDesc`]: Specialized model for fabrics with sheen and subsurface scattering
//!
//! # Material Inputs
//!
//! Each material parameter can be specified as either:
//! - A constant value ([`MaterialInput::Value`])
//! - A texture sample ([`MaterialInput::Texture`])
//!
//! This allows flexible material authoring where some parameters come from textures
//! (e.g., base color from a diffuse map) while others are constant (e.g., roughness = 0.5).
//!
//! # Example
//!
//! ```ignore
//! use monarch_renderer::material::{StandardMaterialDesc, MaterialInput, TextureChannel};
//!
//! // Simple constant-value material
//! let plastic = StandardMaterialDesc {
//!     base_color: MaterialInput::Value([0.8, 0.2, 0.2, 1.0]),  // Red
//!     metallic: MaterialInput::Value(0.0),
//!     roughness: MaterialInput::Value(0.4),
//!     ..Default::default()
//! };
//!
//! // Textured material with packed roughness/metallic
//! let textured = StandardMaterialDesc {
//!     base_color: MaterialInput::Texture {
//!         texture: albedo_texture,
//!         uv_set: 0,
//!         channel: TextureChannel::All,
//!     },
//!     roughness: MaterialInput::Texture {
//!         texture: orm_texture,  // Occlusion/Roughness/Metallic packed
//!         uv_set: 0,
//!         channel: TextureChannel::G,
//!     },
//!     metallic: MaterialInput::Texture {
//!         texture: orm_texture,
//!         uv_set: 0,
//!         channel: TextureChannel::B,
//!     },
//!     ..Default::default()
//! };
//! ```

use monarch_gpu::{Handle, Texture};

// ============================================================================
// MaterialInput - How parameters are specified
// ============================================================================

/// Which channel(s) to sample from a texture.
///
/// When sampling scalar parameters (roughness, metallic, etc.) from packed textures,
/// use single-channel variants to extract the correct value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureChannel {
    /// Use all channels (RGB for color, RGBA for color+alpha).
    #[default]
    All,
    /// Extract red channel only.
    R,
    /// Extract green channel only.
    G,
    /// Extract blue channel only.
    B,
    /// Extract alpha channel only.
    A,
}

/// How a material parameter is specified.
///
/// Material parameters can either be constant values or sampled from textures.
/// This allows mixing constant and textured parameters in a single material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaterialInput<T> {
    /// Constant value for all fragments.
    Value(T),
    /// Sample from a texture.
    Texture {
        /// The texture to sample from.
        texture: Handle<Texture>,
        /// Which UV set to use (0 = primary UVs, 1 = secondary/lightmap UVs, etc.).
        uv_set: u8,
        /// Which channel(s) to sample from the texture.
        channel: TextureChannel,
    },
}

impl<T: Default> Default for MaterialInput<T> {
    fn default() -> Self {
        Self::Value(T::default())
    }
}

impl<T> MaterialInput<T> {
    /// Create a constant value input.
    pub fn value(v: T) -> Self {
        Self::Value(v)
    }

    /// Create a texture input sampling all channels from UV set 0.
    pub fn texture(texture: Handle<Texture>) -> Self {
        Self::Texture {
            texture,
            uv_set: 0,
            channel: TextureChannel::All,
        }
    }

    /// Create a texture input sampling a specific channel from UV set 0.
    pub fn texture_channel(texture: Handle<Texture>, channel: TextureChannel) -> Self {
        Self::Texture {
            texture,
            uv_set: 0,
            channel,
        }
    }

    /// Returns true if this input is a constant value.
    pub fn is_value(&self) -> bool {
        matches!(self, Self::Value(_))
    }

    /// Returns true if this input samples from a texture.
    pub fn is_texture(&self) -> bool {
        matches!(self, Self::Texture { .. })
    }
}

// ============================================================================
// StandardMaterialDesc - Core PBR model
// ============================================================================

/// Standard PBR material descriptor following the Filament "lit" model.
///
/// This is the most common material type, suitable for metals, plastics, wood,
/// stone, and most other real-world surfaces.
///
/// # Parameters
///
/// | Parameter | Type | Range | Description |
/// |-----------|------|-------|-------------|
/// | `base_color` | RGBA | [0,1] | Diffuse albedo (dielectric) or specular color (metallic) |
/// | `metallic` | Scalar | [0,1] | 0 = dielectric, 1 = conductor |
/// | `roughness` | Scalar | [0,1] | Perceptual roughness (0 = mirror, 1 = matte) |
/// | `reflectance` | Scalar | [0,1] | Fresnel reflectance at normal incidence (dielectrics only) |
/// | `emissive` | RGB | [0,∞) | Emissive color (HDR, can exceed 1.0) |
/// | `ambient_occlusion` | Scalar | [0,1] | Pre-baked ambient shadowing |
///
/// # Reflectance Mapping
///
/// The `reflectance` parameter maps to F0 (Fresnel reflectance at normal incidence) as:
/// `F0 = 0.16 * reflectance²`
///
/// Common values:
/// - 0.35 (2% F0): Water
/// - 0.5 (4% F0): Most dielectrics (plastic, glass, etc.)
/// - 0.75 (9% F0): Gemstones
#[derive(Debug, Clone, PartialEq)]
pub struct StandardMaterialDesc {
    /// Base color: diffuse albedo for dielectrics, specular color for metals.
    /// Alpha channel controls transparency.
    pub base_color: MaterialInput<[f32; 4]>,

    /// Metallic factor: 0.0 = dielectric (plastic, wood), 1.0 = metal.
    /// Values between 0 and 1 represent partially metallic surfaces.
    pub metallic: MaterialInput<f32>,

    /// Perceptual roughness: 0.0 = perfectly smooth (mirror), 1.0 = completely rough.
    /// Internally squared to get the actual roughness value for lighting calculations.
    pub roughness: MaterialInput<f32>,

    /// Fresnel reflectance at normal incidence for dielectrics.
    /// Has no effect on fully metallic surfaces. Default 0.5 = ~4% reflectance.
    pub reflectance: MaterialInput<f32>,

    /// Emissive color in linear RGB. Can exceed 1.0 for HDR bloom effects.
    pub emissive: MaterialInput<[f32; 3]>,

    /// Ambient occlusion factor: 1.0 = no occlusion, 0.0 = fully occluded.
    pub ambient_occlusion: MaterialInput<f32>,

    /// Optional normal map for per-pixel surface detail.
    pub normal_map: Option<Handle<Texture>>,
}

impl Default for StandardMaterialDesc {
    fn default() -> Self {
        Self {
            base_color: MaterialInput::Value([1.0, 1.0, 1.0, 1.0]), // White, opaque
            metallic: MaterialInput::Value(0.0),                    // Dielectric
            roughness: MaterialInput::Value(0.5),                   // Medium roughness
            reflectance: MaterialInput::Value(0.5),                 // ~4% F0 (plastic)
            emissive: MaterialInput::Value([0.0, 0.0, 0.0]),        // No emission
            ambient_occlusion: MaterialInput::Value(1.0),           // No occlusion
            normal_map: None,
        }
    }
}

// ============================================================================
// ClearCoatMaterialDesc - Standard + clear coat layer
// ============================================================================

/// Material descriptor with a clear coat layer over the base surface.
///
/// Suitable for car paint, lacquered wood, wet surfaces, and anything with
/// a transparent coating. The clear coat is modeled as a thin dielectric layer
/// with IOR 1.5 (polyurethane), giving F0 = 0.04.
///
/// # Additional Parameters
///
/// | Parameter | Type | Range | Description |
/// |-----------|------|-------|-------------|
/// | `clear_coat` | Scalar | [0,1] | Clear coat layer strength |
/// | `clear_coat_roughness` | Scalar | [0,1] | Roughness of the clear coat layer |
#[derive(Debug, Clone, PartialEq)]
pub struct ClearCoatMaterialDesc {
    /// Base material properties.
    pub base: StandardMaterialDesc,

    /// Clear coat layer strength: 0.0 = no clear coat, 1.0 = full clear coat.
    pub clear_coat: MaterialInput<f32>,

    /// Clear coat roughness: 0.0 = perfectly smooth, 1.0 = rough coating.
    pub clear_coat_roughness: MaterialInput<f32>,

    /// Optional normal map for the clear coat layer (separate from base normal).
    pub clear_coat_normal: Option<Handle<Texture>>,
}

impl Default for ClearCoatMaterialDesc {
    fn default() -> Self {
        Self {
            base: StandardMaterialDesc::default(),
            clear_coat: MaterialInput::Value(1.0),           // Full clear coat
            clear_coat_roughness: MaterialInput::Value(0.0), // Perfectly smooth
            clear_coat_normal: None,
        }
    }
}

// ============================================================================
// AnisotropicMaterialDesc - Standard + directional roughness
// ============================================================================

/// Material descriptor with anisotropic (directional) roughness.
///
/// Suitable for brushed metal, hair, satin fabrics, and any surface where
/// roughness varies with direction. The anisotropy follows the tangent direction.
///
/// # Additional Parameters
///
/// | Parameter | Type | Range | Description |
/// |-----------|------|-------|-------------|
/// | `anisotropy` | Scalar | [-1,1] | Anisotropy strength and direction |
///
/// Positive values stretch highlights along the tangent, negative values
/// stretch along the bitangent.
#[derive(Debug, Clone, PartialEq)]
pub struct AnisotropicMaterialDesc {
    /// Base material properties.
    pub base: StandardMaterialDesc,

    /// Anisotropy amount: 0.0 = isotropic, ±1.0 = maximum anisotropy.
    /// Sign determines direction (positive = tangent, negative = bitangent).
    pub anisotropy: MaterialInput<f32>,

    /// Optional tangent-space direction map for varying anisotropy direction.
    pub anisotropy_direction: Option<Handle<Texture>>,
}

impl Default for AnisotropicMaterialDesc {
    fn default() -> Self {
        Self {
            base: StandardMaterialDesc::default(),
            anisotropy: MaterialInput::Value(0.0), // Isotropic
            anisotropy_direction: None,
        }
    }
}

// ============================================================================
// ClothMaterialDesc - Specialized fabric model
// ============================================================================

/// Specialized material descriptor for cloth and fabric.
///
/// Unlike the standard model, cloth uses a different BRDF that better captures
/// the appearance of woven fabrics. It replaces metallic/reflectance with
/// sheen and subsurface color parameters.
///
/// # Parameters
///
/// | Parameter | Type | Range | Description |
/// |-----------|------|-------|-------------|
/// | `base_color` | RGBA | [0,1] | Fabric base color |
/// | `roughness` | Scalar | [0,1] | Surface roughness |
/// | `sheen_color` | RGB | [0,1] | Specular tint for grazing angles |
/// | `subsurface_color` | RGB | [0,1] | Color tint from light scattering through fibers |
///
/// # Sheen vs Subsurface
///
/// - `sheen_color`: Creates the characteristic "two-tone" look of velvet and similar fabrics
///   where the color shifts at grazing angles.
/// - `subsurface_color`: Simulates light scattering through semi-transparent fibers,
///   useful for thin fabrics where light passes through.
#[derive(Debug, Clone, PartialEq)]
pub struct ClothMaterialDesc {
    /// Base color of the fabric.
    pub base_color: MaterialInput<[f32; 4]>,

    /// Surface roughness.
    pub roughness: MaterialInput<f32>,

    /// Sheen color: specular tint at grazing angles for two-tone fabrics.
    pub sheen_color: MaterialInput<[f32; 3]>,

    /// Subsurface color: tint from light scattering through fibers.
    pub subsurface_color: MaterialInput<[f32; 3]>,

    /// Optional normal map for fabric weave detail.
    pub normal_map: Option<Handle<Texture>>,

    /// Ambient occlusion factor.
    pub ambient_occlusion: MaterialInput<f32>,
}

impl Default for ClothMaterialDesc {
    fn default() -> Self {
        Self {
            base_color: MaterialInput::Value([1.0, 1.0, 1.0, 1.0]),
            roughness: MaterialInput::Value(0.5),
            sheen_color: MaterialInput::Value([0.0, 0.0, 0.0]),      // No sheen
            subsurface_color: MaterialInput::Value([0.0, 0.0, 0.0]), // No subsurface
            normal_map: None,
            ambient_occlusion: MaterialInput::Value(1.0),
        }
    }
}

// ============================================================================
// MaterialDesc - Unified enum for all material types
// ============================================================================

/// Unified material descriptor encompassing all supported material models.
///
/// Use this when you need runtime polymorphism over different material types,
/// such as storing material descriptors in a heterogeneous collection.
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialDesc {
    /// Standard PBR material for most surfaces.
    Standard(StandardMaterialDesc),
    /// Material with clear coat layer.
    ClearCoat(ClearCoatMaterialDesc),
    /// Material with anisotropic roughness.
    Anisotropic(AnisotropicMaterialDesc),
    /// Specialized cloth/fabric material.
    Cloth(ClothMaterialDesc),
}

impl Default for MaterialDesc {
    fn default() -> Self {
        Self::Standard(StandardMaterialDesc::default())
    }
}

impl From<StandardMaterialDesc> for MaterialDesc {
    fn from(m: StandardMaterialDesc) -> Self {
        Self::Standard(m)
    }
}

impl From<ClearCoatMaterialDesc> for MaterialDesc {
    fn from(m: ClearCoatMaterialDesc) -> Self {
        Self::ClearCoat(m)
    }
}

impl From<AnisotropicMaterialDesc> for MaterialDesc {
    fn from(m: AnisotropicMaterialDesc) -> Self {
        Self::Anisotropic(m)
    }
}

impl From<ClothMaterialDesc> for MaterialDesc {
    fn from(m: ClothMaterialDesc) -> Self {
        Self::Cloth(m)
    }
}
