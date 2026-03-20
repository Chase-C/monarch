use std::path::Path;

use glam::Mat4;
use monarch_gpu::gpu::Api;
use monarch_rendering::mesh::{MeshDesc, MeshIndices, MeshUsage};
use monarch_gpu::types::rendering::PrimitiveTopology;

use crate::{
    AssetHandle, AssetManager, GpuUploadBridge, ImageDecodeBridge, StorageRef,
};

use super::error::GltfError;
use super::material::GltfMaterial;
use super::primitive::PrimitiveData;
use super::scene::{GltfMesh, GltfScene};
use super::vertex::GltfVertex;

/// Load a glTF scene, creating texture assets and uploading mesh data to the GPU.
///
/// This function:
/// 1. Parses the glTF file at `path`
/// 2. Creates texture assets wired through `ImageDecodeBridge` and `GpuUploadBridge`
/// 3. Extracts materials from the glTF PBR data
/// 4. Builds GPU meshes from primitives using `V::from_primitive()`
///
/// Texture assets are loaded asynchronously via the asset pipeline. Call
/// `AssetManager::run_bridge` each frame to drive the loading.
pub fn load_gltf_scene<V, A>(
    path: &str,
    rm: &mut A::ResourceManager,
    assets: &AssetManager,
) -> Result<GltfScene<V>, GltfError>
where
    V: GltfVertex,
    A: Api + 'static,
{
    let (document, buffers, _images) = gltf::import(path)?;
    let gltf_dir = Path::new(path)
        .parent()
        .unwrap_or_else(|| Path::new("."));

    // --- Create texture assets ---
    let mut image_handles: Vec<AssetHandle> = Vec::new();
    for image in document.images() {
        match image.source() {
            gltf::image::Source::Uri { uri, .. } => {
                let image_path = gltf_dir.join(uri);
                let handle = assets
                    .create()
                    .named(uri)
                    .with(StorageRef::new(&image_path))
                    .bridge::<ImageDecodeBridge>()
                    .build();
                assets.enroll_bridge::<GpuUploadBridge<A>>(handle.id());
                image_handles.push(handle);
            }
            gltf::image::Source::View { .. } => {
                log::warn!("Embedded glTF images not yet supported; using placeholder");
                let handle = assets.create().named("embedded_image").build();
                image_handles.push(handle);
            }
        }
    }

    // Map glTF texture index -> AssetId (via the texture's source image index).
    let texture_asset_ids = document
        .textures()
        .map(|tex| image_handles[tex.source().index()].id())
        .collect();

    // --- Extract materials ---
    let materials: Vec<GltfMaterial> = document
        .materials()
        .map(|mat| GltfMaterial::from_gltf(&mat))
        .collect();

    // --- Extract meshes ---
    let mut meshes = Vec::new();

    for node in document.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let node_transform = Mat4::from_cols_array_2d(&node.transform().matrix());

        for primitive in mesh.primitives() {
            let prim_data = PrimitiveData::from_gltf(&primitive, &buffers)?;
            let vertices = V::from_primitive(&prim_data);

            let mesh_desc = MeshDesc {
                debug_name: None,
                vertices: &vertices,
                indices: prim_data.indices.as_deref().map(MeshIndices::U32),
                usage: MeshUsage::Static,
                primitive_topology: PrimitiveTopology::TriangleList,
                bounds: None,
            };

            let built_mesh = mesh_desc.build(rm)?;

            meshes.push(GltfMesh {
                mesh: built_mesh,
                transform: node_transform,
                material_index: primitive.material().index(),
            });
        }
    }

    log::info!(
        "glTF scene loaded: {} meshes, {} materials, {} textures",
        meshes.len(),
        materials.len(),
        image_handles.len(),
    );

    Ok(GltfScene {
        meshes,
        materials,
        texture_asset_ids,
        texture_handles: image_handles,
    })
}
