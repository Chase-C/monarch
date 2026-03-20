use glam::Mat4;
use monarch_rendering::mesh::{Mesh, VertexFormat};

use crate::{AssetHandle, AssetId};

use super::material::GltfMaterial;

/// A single mesh extracted from a glTF scene.
pub struct GltfMesh<V: VertexFormat> {
    /// The uploaded GPU mesh.
    pub mesh: Mesh<V>,
    /// World-space transform from the glTF node hierarchy.
    pub transform: Mat4,
    /// Index into [`GltfScene::materials`], if this primitive has a material.
    pub material_index: Option<usize>,
}

/// A complete glTF scene: meshes, materials, and texture asset references.
pub struct GltfScene<V: VertexFormat> {
    /// All mesh primitives with their transforms.
    pub meshes: Vec<GltfMesh<V>>,
    /// All materials in the glTF document.
    pub materials: Vec<GltfMaterial>,
    /// Maps glTF texture index to an [`AssetId`] in the asset manager.
    ///
    /// Material texture indices (e.g. `GltfMaterial::base_color_texture`)
    /// index into this vector to resolve the corresponding asset.
    pub texture_asset_ids: Vec<AssetId>,
    /// Held to prevent early asset destruction. Drop the scene to release.
    pub texture_handles: Vec<AssetHandle>,
}
