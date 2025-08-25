use crate::vertex_format::VertexFormat;
use crate::desc::{MeshDesc, MeshIndices};
use std::marker::PhantomData;

/// Builder for procedural mesh generation with common geometric primitives.
///
/// Provides convenient methods for creating basic shapes and supports
/// arbitrary vertex formats through the VertexFormat trait system.
#[derive(Debug, Clone)]
pub struct MeshBuilder<V: VertexFormat> {
    vertices: Vec<V>,
    indices: Vec<u32>,
    _phantom: PhantomData<V>,
}

impl<V: VertexFormat> MeshBuilder<V> {
    /// Create a new empty mesh builder
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            _phantom: PhantomData,
        }
    }
    
    /// Add vertices to the mesh
    pub fn vertices(mut self, vertices: Vec<V>) -> Self {
        self.vertices = vertices;
        self
    }
    
    /// Add indices to the mesh
    pub fn indices(mut self, indices: Vec<u32>) -> Self {
        self.indices = indices;
        self
    }
    
    /// Get a reference to the current vertices
    pub fn get_vertices(&self) -> &[V] {
        &self.vertices
    }
    
    /// Get a mutable reference to the vertices for modification
    pub fn get_vertices_mut(&mut self) -> &mut Vec<V> {
        &mut self.vertices
    }
    
    /// Get a reference to the current indices
    pub fn get_indices(&self) -> &[u32] {
        &self.indices
    }
    
    /// Get a mutable reference to the indices for modification
    pub fn get_indices_mut(&mut self) -> &mut Vec<u32> {
        &mut self.indices
    }
    
    /// Build the final MeshDesc for resource creation
    pub fn build(self) -> MeshDesc<V> {
        let indices = if self.indices.is_empty() {
            None
        } else if self.indices.iter().all(|&i| i <= u16::MAX as u32) {
            // Use 16-bit indices if possible for memory efficiency
            Some(MeshIndices::U16(
                self.indices.into_iter().map(|i| i as u16).collect()
            ))
        } else {
            Some(MeshIndices::U32(self.indices))
        };
        
        MeshDesc::default()
            .vertices(self.vertices)
            .indices(indices)
    }
}

impl<V: VertexFormat> Default for MeshBuilder<V> {
    fn default() -> Self {
        Self::new()
    }
}

// AIDEV-NOTE: Placeholder implementations for common mesh shapes
// These will be implemented once we have concrete vertex format examples
impl<V: VertexFormat> MeshBuilder<V> {
    /// Generate a cube mesh (placeholder - requires vertex format implementation)
    ///
    /// # Arguments
    /// * `size` - Side length of the cube
    pub fn cube(_size: f32) -> Self {
        // AIDEV-TODO: Implement cube generation once we have a concrete vertex format
        // This requires knowledge of position field layout in V
        todo!("Cube generation requires vertex format introspection")
    }
    
    /// Generate a sphere mesh (placeholder - requires vertex format implementation)
    ///
    /// # Arguments  
    /// * `radius` - Radius of the sphere
    /// * `segments` - Number of horizontal and vertical segments
    pub fn sphere(_radius: f32, _segments: u32) -> Self {
        // AIDEV-TODO: Implement sphere generation once we have a concrete vertex format
        todo!("Sphere generation requires vertex format introspection")
    }
    
    /// Generate a plane mesh (placeholder - requires vertex format implementation)
    ///
    /// # Arguments
    /// * `width` - Width of the plane
    /// * `height` - Height of the plane
    pub fn plane(_width: f32, _height: f32) -> Self {
        // AIDEV-TODO: Implement plane generation once we have a concrete vertex format
        todo!("Plane generation requires vertex format introspection")
    }
    
    /// Transform all vertices by a matrix (placeholder)
    pub fn transform(&mut self, _matrix: &[f32; 16]) -> &mut Self {
        // AIDEV-TODO: Implement vertex transformation once we have position field access
        todo!("Vertex transformation requires vertex format introspection")
    }
    
    /// Recalculate vertex normals (placeholder)
    pub fn recalculate_normals(&mut self) -> &mut Self {
        // AIDEV-TODO: Implement normal calculation once we have position/normal field access
        todo!("Normal calculation requires vertex format introspection")
    }
}