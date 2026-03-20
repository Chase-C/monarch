/// Alpha rendering mode from the glTF spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlphaMode {
    Opaque,
    Mask,
    Blend,
}

/// Material data extracted from a glTF PBR metallic-roughness material.
///
/// Faithfully mirrors the glTF 2.0 material spec. Texture fields are
/// indices into [`GltfScene::texture_asset_ids`](super::scene::GltfScene::texture_asset_ids).
#[derive(Debug, Clone)]
pub struct GltfMaterial {
    pub base_color_factor: [f32; 4],
    pub base_color_texture: Option<usize>,
    pub metallic_factor: f32,
    pub roughness_factor: f32,
    pub metallic_roughness_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub normal_scale: f32,
    pub occlusion_texture: Option<usize>,
    pub occlusion_strength: f32,
    pub emissive_texture: Option<usize>,
    pub emissive_factor: [f32; 3],
    pub alpha_mode: AlphaMode,
    pub alpha_cutoff: f32,
    pub double_sided: bool,
}

impl GltfMaterial {
    /// Extract material data from a glTF material.
    pub fn from_gltf(mat: &gltf::Material) -> Self {
        let pbr = mat.pbr_metallic_roughness();

        Self {
            base_color_factor: pbr.base_color_factor(),
            base_color_texture: pbr
                .base_color_texture()
                .map(|info| info.texture().index()),
            metallic_factor: pbr.metallic_factor(),
            roughness_factor: pbr.roughness_factor(),
            metallic_roughness_texture: pbr
                .metallic_roughness_texture()
                .map(|info| info.texture().index()),
            normal_texture: mat
                .normal_texture()
                .map(|info| info.texture().index()),
            normal_scale: mat.normal_texture().map_or(1.0, |info| info.scale()),
            occlusion_texture: mat
                .occlusion_texture()
                .map(|info| info.texture().index()),
            occlusion_strength: mat
                .occlusion_texture()
                .map_or(1.0, |info| info.strength()),
            emissive_texture: mat
                .emissive_texture()
                .map(|info| info.texture().index()),
            emissive_factor: mat.emissive_factor(),
            alpha_mode: match mat.alpha_mode() {
                gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
                gltf::material::AlphaMode::Mask => AlphaMode::Mask,
                gltf::material::AlphaMode::Blend => AlphaMode::Blend,
            },
            alpha_cutoff: mat.alpha_cutoff().unwrap_or(0.5),
            double_sided: mat.double_sided(),
        }
    }
}
