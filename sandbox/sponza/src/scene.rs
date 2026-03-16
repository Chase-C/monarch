//! glTF scene loading and asset creation.

use monarch_assets::{
    AssetHandle, AssetId, GltfMaterial, GltfVertex, PrimitiveData,
    load_gltf_scene,
};
use monarch_gpu as gpu;
use monarch_rendering::mesh::{MeshInstance, VertexFormat};

/// A vertex with position, normal, and texture coordinates.
#[derive(VertexFormat, Clone, Copy, Debug)]
#[repr(C)]
pub struct Vertex {
    #[vertex(location = 0)]
    pub position: [f32; 3],
    #[vertex(location = 1)]
    pub normal: [f32; 3],
    #[vertex(location = 2)]
    pub uv: [f32; 2],
}

impl GltfVertex for Vertex {
    fn from_primitive(data: &PrimitiveData) -> Vec<Self> {
        let normals = data.normals.as_deref();
        let uvs = data.tex_coords_0.as_deref();
        (0..data.positions.len())
            .map(|i| Vertex {
                position: data.positions[i],
                normal: normals.map_or([0.0, 1.0, 0.0], |n| n[i]),
                uv: uvs.map_or([0.0, 0.0], |t| t[i]),
            })
            .collect()
    }
}

/// Per-mesh rendering data with app-specific GPU pointers.
pub struct SceneMesh {
    pub instance: MeshInstance<Vertex>,
    pub material_index: Option<usize>,
    pub model_buffer: gpu::Handle<gpu::Buffer>,
    pub model_gpu_ptr: u64,
    pub vertex_gpu_ptr: u64,
}

/// All data loaded from a glTF scene.
pub struct SceneData {
    pub meshes: Vec<SceneMesh>,
    pub materials: Vec<GltfMaterial>,
    /// Maps glTF texture index -> AssetId for the texture asset.
    pub texture_asset_ids: Vec<AssetId>,
    /// Holds asset handles to prevent early destruction.
    pub _texture_handles: Vec<AssetHandle>,
}

/// Load a glTF scene, creating texture assets in the asset manager and
/// uploading mesh data directly to the GPU.
pub fn load_scene<A: gpu::Api + 'static>(
    path: &str,
    rm: &mut A::ResourceManager,
    assets: &monarch_assets::AssetManager,
) -> Result<SceneData, Box<dyn std::error::Error>> {
    let gltf_scene = load_gltf_scene::<Vertex, A>(path, rm, assets)?;

    // Wrap each GltfMesh in a MeshInstance and create app-specific GPU buffers.
    let mut meshes = Vec::with_capacity(gltf_scene.meshes.len());
    for gltf_mesh in gltf_scene.meshes {
        let instance = MeshInstance::new(gltf_mesh.mesh)
            .with_transform(gltf_mesh.transform);

        let (model_buffer, model_gpu_ptr) = instance.create_model_buffer(rm)?;
        let vertex_gpu_ptr = instance.vertex_gpu_ptr(rm)?;

        meshes.push(SceneMesh {
            instance,
            material_index: gltf_mesh.material_index,
            model_buffer,
            model_gpu_ptr,
            vertex_gpu_ptr,
        });
    }

    Ok(SceneData {
        meshes,
        materials: gltf_scene.materials,
        texture_asset_ids: gltf_scene.texture_asset_ids,
        _texture_handles: gltf_scene.texture_handles,
    })
}
