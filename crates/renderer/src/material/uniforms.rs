//! Uniform buffer layouts for material parameters.
//!
//! These structs use std140 layout for compatibility with GLSL uniform buffers.

/// Uniform buffer layout for standard PBR materials.
///
/// Size: 48 bytes (aligned to 16)
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct StandardMaterialUniforms {
    /// Base color RGBA.
    pub base_color: [f32; 4], // offset 0, size 16
    /// Metallic factor.
    pub metallic: f32, // offset 16, size 4
    /// Roughness factor.
    pub roughness: f32, // offset 20, size 4
    /// Reflectance (F0) for dielectrics.
    pub reflectance: f32, // offset 24, size 4
    /// Ambient occlusion factor.
    pub ambient_occlusion: f32, // offset 28, size 4
    /// Emissive color RGB + padding.
    pub emissive: [f32; 4], // offset 32, size 16 (w unused, for alignment)
}

/// Uniform buffer layout for clear coat materials.
///
/// Size: 64 bytes (aligned to 16)
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct ClearCoatMaterialUniforms {
    /// Base standard material uniforms.
    pub base: StandardMaterialUniforms, // offset 0, size 48
    /// Clear coat strength.
    pub clear_coat: f32, // offset 48, size 4
    /// Clear coat roughness.
    pub clear_coat_roughness: f32, // offset 52, size 4
    /// Padding for 16-byte alignment.
    pub _pad: [f32; 2], // offset 56, size 8
}

/// Uniform buffer layout for anisotropic materials.
///
/// Size: 64 bytes (aligned to 16)
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct AnisotropicMaterialUniforms {
    /// Base standard material uniforms.
    pub base: StandardMaterialUniforms, // offset 0, size 48
    /// Anisotropy amount (-1 to 1).
    pub anisotropy: f32, // offset 48, size 4
    /// Padding for 16-byte alignment.
    pub _pad: [f32; 3], // offset 52, size 12
}

/// Uniform buffer layout for cloth materials.
///
/// Size: 64 bytes (aligned to 16)
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, Default)]
pub struct ClothMaterialUniforms {
    /// Base color RGBA.
    pub base_color: [f32; 4], // offset 0, size 16
    /// Roughness factor.
    pub roughness: f32, // offset 16, size 4
    /// Ambient occlusion factor.
    pub ambient_occlusion: f32, // offset 20, size 4
    /// Padding.
    pub _pad0: [f32; 2], // offset 24, size 8
    /// Sheen color RGB + padding.
    pub sheen_color: [f32; 4], // offset 32, size 16 (w unused)
    /// Subsurface color RGB + padding.
    pub subsurface_color: [f32; 4], // offset 48, size 16 (w unused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    #[test]
    fn test_standard_layout() {
        assert_eq!(size_of::<StandardMaterialUniforms>(), 48);
        assert_eq!(align_of::<StandardMaterialUniforms>(), 16);
    }

    #[test]
    fn test_clearcoat_layout() {
        assert_eq!(size_of::<ClearCoatMaterialUniforms>(), 64);
        assert_eq!(align_of::<ClearCoatMaterialUniforms>(), 16);
    }

    #[test]
    fn test_anisotropic_layout() {
        assert_eq!(size_of::<AnisotropicMaterialUniforms>(), 64);
        assert_eq!(align_of::<AnisotropicMaterialUniforms>(), 16);
    }

    #[test]
    fn test_cloth_layout() {
        assert_eq!(size_of::<ClothMaterialUniforms>(), 64);
        assert_eq!(align_of::<ClothMaterialUniforms>(), 16);
    }
}
