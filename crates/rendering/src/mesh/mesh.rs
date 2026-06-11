use super::bounds::BoundingSphere;
use super::desc::{IndexType, MeshIndices, MeshUsage};
use super::traits::VertexFormat;
use monarch_gpu::{Buffer, Handle};
use std::marker::PhantomData;

/// Type-safe mesh resource containing vertex and optional index data.
///
/// Meshes are parameterized by their vertex format to ensure compile-time
/// compatibility with GPU pipelines and prevent vertex layout mismatches.
#[derive(Debug, Clone)]
pub struct Mesh<V: VertexFormat> {
    /// Handle to the vertex buffer on the GPU
    pub vertex_buffer: Handle<Buffer>,

    /// Optional index data for indexed meshes
    pub indices: Option<IndexData>,

    /// Number of vertices in the mesh
    pub vertex_count: u32,

    /// Usage pattern for update optimization
    pub usage: MeshUsage,

    /// Bounding sphere for frustum culling
    pub bounds: BoundingSphere,

    /// Debug name for identification
    pub debug_name: Option<String>,

    /// Phantom data to enforce vertex format at compile time
    _phantom: PhantomData<V>,
}

/// Index data for indexed meshes
#[derive(Debug, Clone)]
pub struct IndexData {
    /// Handle to the index buffer on the GPU
    pub buffer: Handle<Buffer>,

    /// Number of indices in the buffer
    pub count: u32,

    /// Index type (U16 or U32)
    pub index_type: IndexType,
}

impl IndexData {
    /// Create new index data
    pub fn new(
        buffer: Handle<Buffer>,
        count: u32,
        index_type: IndexType,
    ) -> Self {
        Self {
            buffer,
            count,
            index_type,
        }
    }

    /// Get the number of primitives this index buffer represents (assuming triangles)
    pub fn primitive_count(&self) -> u32 {
        self.count / 3
    }
}

impl<V: VertexFormat> Mesh<V> {
    /// Create a new mesh from GPU buffer handles.
    ///
    /// This is typically called internally by Renderer::create_mesh.
    /// Most users should use MeshDesc and the builder pattern instead.
    pub fn new(
        vertex_buffer: Handle<Buffer>,
        index_buffer: Option<Handle<Buffer>>,
        vertex_count: u32,
        indices: Option<MeshIndices<'_>>,
        usage: MeshUsage,
        bounds: BoundingSphere,
        debug_name: Option<&str>,
    ) -> Self {
        let index_data = match (index_buffer, indices) {
            (Some(buffer), Some(indices)) => Some(IndexData::new(buffer, indices.len() as u32, indices.index_type())),
            _ => None,
        };

        Self {
            vertex_buffer,
            indices: index_data,
            vertex_count,
            usage,
            bounds,
            debug_name: debug_name.map(String::from),
            _phantom: PhantomData,
        }
    }

    /// Get the bounding sphere for this mesh.
    pub fn bounds(&self) -> &BoundingSphere {
        &self.bounds
    }

    /// Returns true if this is an indexed mesh
    pub fn is_indexed(&self) -> bool {
        self.indices.is_some()
    }

    /// Get the number of primitives this mesh will render
    pub fn primitive_count(&self) -> u32 {
        match &self.indices {
            Some(index_data) => index_data.primitive_count(),
            None => self.vertex_count / 3, // Assuming triangles
        }
    }

    /// Get the number of elements to draw (index count if indexed, vertex count otherwise).
    pub fn draw_count(&self) -> u32 {
        match &self.indices {
            Some(index_data) => index_data.count,
            None => self.vertex_count,
        }
    }

    /// Get the index buffer handle, if this is an indexed mesh.
    pub fn index_buffer_handle(&self) -> Option<Handle<Buffer>> {
        self.indices.as_ref().map(|i| i.buffer)
    }

    /// Get the stride (size in bytes) of a single vertex
    pub fn vertex_stride(&self) -> u32 {
        V::stride()
    }
}

/// Specialized mesh types for different use cases
///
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
    VertexBufferCreation(#[source] monarch_gpu::ResourceError),

    #[error("Index buffer creation failed: {0}")]
    IndexBufferCreation(#[source] monarch_gpu::ResourceError),

    #[error("Invalid index data: {0}")]
    InvalidIndices(String),

    #[error("Mesh update failed: {0}")]
    UpdateFailed(#[source] monarch_gpu::ResourceError),

    #[error("Model buffer creation failed: {0}")]
    ModelBufferCreation(#[source] monarch_gpu::ResourceError),

    #[error("Model buffer upload failed: {0}")]
    ModelUpload(#[source] monarch_gpu::ResourceError),

    #[error("GPU address retrieval failed: {0}")]
    GpuAddress(#[source] monarch_gpu::ResourceError),
}
