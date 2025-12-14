use super::traits::VertexFormat;
use crate::gpu_driven::BoundingSphere;
use monarch_gpu::types::rendering::PrimitiveTopology;

/// Builder-style descriptor for creating mesh resources.
///
/// Provides a type-safe interface for specifying vertex data, indices,
/// and mesh properties for GPU resource creation. Borrows vertex and index
/// data to avoid intermediate allocations before GPU upload.
#[derive(Debug, Clone, Copy, monarch_builder_macro::ChainableBuilder)]
pub struct MeshDesc<'a, V: VertexFormat> {
    /// Optional debug name for identification in debugging tools
    #[builder(into)]
    pub debug_name: Option<&'a str>,

    /// Vertex data for the mesh (borrowed slice)
    pub vertices: &'a [V],

    /// Optional index data (None for non-indexed meshes)
    pub indices: Option<MeshIndices<'a>>,

    /// How frequently the mesh will be updated
    pub usage: MeshUsage,

    /// Primitive topology for rendering
    pub primitive_topology: PrimitiveTopology,

    /// Optional bounding sphere for frustum culling.
    /// If None, bounds will be computed from vertex data during mesh creation.
    pub bounds: Option<BoundingSphere>,
}

impl<V: VertexFormat> Default for MeshDesc<'_, V> {
    fn default() -> Self {
        Self {
            debug_name: None,
            vertices: &[],
            indices: None,
            usage: MeshUsage::Static,
            primitive_topology: PrimitiveTopology::TriangleList,
            bounds: None,
        }
    }
}

/// Index data for indexed meshes supporting 16-bit or 32-bit indices.
///
/// The GPU will use these indices to reference vertices, reducing memory usage
/// for meshes with shared vertices. Borrows the index slice to avoid allocation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeshIndices<'a> {
    /// 16-bit indices (supports up to 65,535 vertices)
    U16(&'a [u16]),
    /// 32-bit indices (supports up to 4,294,967,295 vertices)
    U32(&'a [u32]),
}

impl MeshIndices<'_> {
    /// Returns the number of indices
    pub fn len(&self) -> usize {
        match self {
            MeshIndices::U16(indices) => indices.len(),
            MeshIndices::U32(indices) => indices.len(),
        }
    }

    /// Returns true if there are no indices
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the byte size of the index buffer
    pub fn byte_size(&self) -> usize {
        match self {
            MeshIndices::U16(indices) => std::mem::size_of_val(*indices),
            MeshIndices::U32(indices) => std::mem::size_of_val(*indices),
        }
    }

    /// Returns the index type for GPU pipeline configuration
    pub fn index_type(&self) -> IndexType {
        match self {
            MeshIndices::U16(_) => IndexType::U16,
            MeshIndices::U32(_) => IndexType::U32,
        }
    }
}

/// GPU index buffer format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndexType {
    /// 16-bit unsigned integers
    U16,
    /// 32-bit unsigned integers
    U32,
}

/// Expected update frequency for mesh optimization.
///
/// Guides memory allocation and transfer strategies for optimal performance
/// based on how often the mesh data changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeshUsage {
    /// Mesh never changes after creation (optimal for static world geometry)
    Static,
    /// Mesh is updated frequently from CPU (particle systems, UI, dynamic objects)
    Dynamic,
    /// Mesh is updated on GPU side (compute shaders, tessellation, procedural generation)
    Streaming,
}
