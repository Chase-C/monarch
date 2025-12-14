/// Description of a single vertex attribute for GPU pipeline creation.
///
/// Contains the shader location, byte offset within the vertex struct,
/// and the GPU data format for proper interpretation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VertexAttribute {
    /// Shader input location (layout(location = N) in GLSL)
    pub location: u32,
    /// Byte offset from start of vertex struct
    pub offset: u32,
    /// GPU format for this attribute
    pub format: monarch_gpu::types::rendering::ImageFormat,
}

/// Trait for vertex formats that can be used with GPU pipelines.
///
/// This trait provides compile-time vertex layout information and is typically
/// implemented via the `#[derive(VertexFormat)]` procedural macro.
pub trait VertexFormat: Copy + Clone + Send + Sync + 'static {
    /// Compile-time array of vertex attributes with locations, offsets, and formats
    const ATTRIBUTES: &'static [VertexAttribute];

    /// Compile-time array of buffer attributes for GPU pipeline creation
    const BUFFER_ATTRIBUTES: &'static [monarch_gpu::types::shaders::BufferAttributes];

    /// Generate a BufferBinding descriptor for pipeline creation
    fn binding_desc() -> monarch_gpu::types::shaders::BufferBinding<'static>;

    /// Size in bytes of a single vertex
    fn stride() -> u32;
}
