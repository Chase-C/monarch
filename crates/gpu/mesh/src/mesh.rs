use crate::vertex_format::VertexFormat;
use crate::desc::{MeshDesc, MeshIndices, MeshUsage, IndexType};
use monarch_gpu::{Handle, Buffer, types::BufferUsage};
use std::marker::PhantomData;

/// Type-safe mesh resource containing vertex and optional index data.
///
/// Meshes are parameterized by their vertex format to ensure compile-time
/// compatibility with GPU pipelines and prevent vertex layout mismatches.
#[derive(Debug, Clone)]
pub struct Mesh<V: VertexFormat> {
    /// Handle to the vertex buffer on the GPU
    pub vertex_buffer: Handle<Buffer>,
    
    /// Optional handle to the index buffer
    pub index_buffer: Option<Handle<Buffer>>,
    
    /// Number of vertices in the mesh
    pub vertex_count: u32,
    
    /// Number of indices (if indexed mesh)
    pub index_count: Option<u32>,
    
    /// Index type for indexed meshes
    pub index_type: Option<IndexType>,
    
    /// Usage pattern for update optimization
    pub usage: MeshUsage,
    
    /// Debug name for identification
    pub debug_name: Option<String>,
    
    /// Phantom data to enforce vertex format at compile time
    _phantom: PhantomData<V>,
}

impl<V: VertexFormat> Mesh<V> {
    /// Create a new mesh from GPU buffer handles.
    ///
    /// This is typically called internally by ResourceManager::create_mesh.
    /// Most users should use MeshDesc and the builder pattern instead.
    pub fn new(
        vertex_buffer: Handle<Buffer>,
        index_buffer: Option<Handle<Buffer>>,
        vertex_count: u32,
        indices: Option<&MeshIndices>,
        usage: MeshUsage,
        debug_name: Option<String>,
    ) -> Self {
        let (index_count, index_type) = match indices {
            Some(indices) => (Some(indices.len() as u32), Some(indices.index_type())),
            None => (None, None),
        };
        
        Self {
            vertex_buffer,
            index_buffer,
            vertex_count,
            index_count,
            index_type,
            usage,
            debug_name,
            _phantom: PhantomData,
        }
    }
    
    /// Returns true if this is an indexed mesh
    pub fn is_indexed(&self) -> bool {
        self.index_buffer.is_some()
    }
    
    /// Get the number of primitives this mesh will render
    pub fn primitive_count(&self) -> u32 {
        match self.index_count {
            Some(indices) => indices / 3, // Assuming triangles
            None => self.vertex_count / 3,
        }
    }
    
    /// Get the vertex format binding description for pipeline compatibility
    pub fn vertex_binding(&self) -> monarch_gpu::types::shaders::BufferBinding {
        V::binding_desc()
    }
    
    /// Get the stride (size in bytes) of a single vertex
    pub fn vertex_stride(&self) -> u32 {
        V::stride()
    }
}

/// Specialized mesh types for different use cases

/// Static mesh that never changes after creation (optimal for world geometry)
pub type StaticMesh<V> = Mesh<V>;

/// Dynamic mesh with CPU-side updates (particles, animated objects)
pub type DynamicMesh<V> = Mesh<V>;

/// GPU-resident mesh with streaming updates (procedural, compute-generated)
pub type StreamingMesh<V> = Mesh<V>;

/// Error types for mesh operations
#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error("Empty vertex data provided")]
    EmptyVertices,
    
    #[error("Vertex buffer creation failed: {0}")]
    VertexBufferCreation(String),
    
    #[error("Index buffer creation failed: {0}")]
    IndexBufferCreation(String),
    
    #[error("Invalid index data: {0}")]
    InvalidIndices(String),
    
    #[error("Mesh update failed: {0}")]
    UpdateFailed(String),
}