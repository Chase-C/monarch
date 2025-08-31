use crate::traits::VertexFormat;
use monarch_gpu::types::rendering::PrimitiveTopology;

/// Builder-style descriptor for creating mesh resources.
///
/// Provides a type-safe interface for specifying vertex data, indices,
/// and mesh properties for GPU resource creation.
#[derive(Debug, Clone, monarch_builder_macro::ChainableBuilder)]
pub struct MeshDesc<V: VertexFormat> {
    /// Optional debug name for identification in debugging tools
    #[builder(into)]
    pub debug_name: Option<String>,
    
    /// Vertex data for the mesh
    #[builder(into)]
    pub vertices: Vec<V>,
    
    /// Optional index data (None for non-indexed meshes)
    pub indices: Option<MeshIndices>,
    
    /// How frequently the mesh will be updated
    pub usage: MeshUsage,
    
    /// Primitive topology for rendering
    pub primitive_topology: PrimitiveTopology,
}

impl<V: VertexFormat> Default for MeshDesc<V> {
    fn default() -> Self {
        Self {
            debug_name: None,
            vertices: Vec::new(),
            indices: None,
            usage: MeshUsage::Static,
            primitive_topology: PrimitiveTopology::TriangleList,
        }
    }
}

impl<V: VertexFormat> MeshDesc<V> {
    /// Set indices with automatic optimization between 16-bit and 32-bit formats.
    /// 
    /// This method will automatically choose 16-bit indices if all values fit,
    /// otherwise it will use 32-bit indices for memory efficiency.
    pub fn indices_optimized(mut self, indices: Vec<u32>) -> Self {
        if indices.is_empty() {
            self.indices = None;
        } else if indices.iter().all(|&i| i <= u16::MAX as u32) {
            // Use 16-bit indices if possible for memory efficiency
            self.indices = Some(MeshIndices::U16(
                indices.into_iter().map(|i| i as u16).collect()
            ));
        } else {
            self.indices = Some(MeshIndices::U32(indices));
        }
        self
    }
}

/// Index data for indexed meshes supporting 16-bit or 32-bit indices.
///
/// The GPU will use these indices to reference vertices, reducing memory usage
/// for meshes with shared vertices.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshIndices {
    /// 16-bit indices (supports up to 65,535 vertices)
    U16(Vec<u16>),
    /// 32-bit indices (supports up to 4,294,967,295 vertices)
    U32(Vec<u32>),
}

impl MeshIndices {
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
            MeshIndices::U16(indices) => indices.len() * std::mem::size_of::<u16>(),
            MeshIndices::U32(indices) => indices.len() * std::mem::size_of::<u32>(),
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