use monarch_rendering::mesh::VertexFormat;

use super::primitive::PrimitiveData;

/// Trait for vertex types that can be constructed from glTF primitive data.
///
/// Implementors select which attributes they need from [`PrimitiveData`]
/// and construct a vertex buffer. This allows applications to define their
/// own vertex layouts while using the shared glTF loader.
///
/// # Example
///
/// ```ignore
/// #[derive(VertexFormat, Clone, Copy)]
/// #[repr(C)]
/// struct Vertex {
///     #[vertex(location = 0)]
///     position: [f32; 3],
///     #[vertex(location = 1)]
///     normal: [f32; 3],
///     #[vertex(location = 2)]
///     uv: [f32; 2],
/// }
///
/// impl GltfVertex for Vertex {
///     fn from_primitive(data: &PrimitiveData) -> Vec<Self> {
///         let normals = data.normals.as_deref();
///         let uvs = data.tex_coords_0.as_deref();
///         (0..data.positions.len())
///             .map(|i| Vertex {
///                 position: data.positions[i],
///                 normal: normals.map_or([0.0, 1.0, 0.0], |n| n[i]),
///                 uv: uvs.map_or([0.0, 0.0], |t| t[i]),
///             })
///             .collect()
///     }
/// }
/// ```
pub trait GltfVertex: VertexFormat {
    /// Build a vertex buffer from pre-extracted primitive data.
    ///
    /// The returned `Vec` must have exactly `data.positions.len()` elements.
    fn from_primitive(data: &PrimitiveData) -> Vec<Self>;
}
