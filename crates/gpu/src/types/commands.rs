use crate::types::{
    primitives::{Range, DispatcherTag},
    rendering::ImageAspect,
    resources::{Handle, Shader, Buffer, BindGroup, Texture, Semaphore, BindGroupLayout},
    shaders::BindingType,
};

/// Resource binding for shader descriptor sets.
///
/// Maps specific GPU resources (buffers and textures) to shader binding points.
/// Each variant corresponds to a Vulkan descriptor type and determines how the
/// resource can be accessed within shaders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binding {
    /// Texture sampler for sampling operations (no image data)
    Sampler(Handle<Texture>),
    /// Combined texture image and sampler for fragment shader sampling
    CombinedImageSampler(Handle<Texture>),
    /// Read-only texture image for shader sampling (sampler provided separately)
    SampledImage(Handle<Texture>),
    /// Read-write texture image for compute shader storage operations
    StorageImage(Handle<Texture>),
    /// Read-only formatted buffer data accessible as texels in shaders
    UniformTexelBuffer(Handle<Buffer>),
    /// Read-write formatted buffer data accessible as texels in shaders
    StorageTexelBuffer(Handle<Buffer>),
    /// Read-only buffer for uniform data (constants, matrices, lighting params)
    UniformBuffer(Handle<Buffer>),
    /// Read-write buffer for large data arrays and compute shader results
    StorageBuffer(Handle<Buffer>),
    /// Framebuffer attachment for reading pixel data from previous render passes
    InputAttachment(Handle<Texture>),
}

impl Binding {
    pub(crate) fn get_type(&self) -> BindingType {
        match self {
            Binding::Sampler(_) => BindingType::Sampler,
            Binding::CombinedImageSampler(_) => BindingType::CombinedImageSampler,
            Binding::SampledImage(_) => BindingType::SampledImage,
            Binding::StorageImage(_) => BindingType::StorageImage,
            Binding::UniformTexelBuffer(_) => BindingType::UniformTexelBuffer,
            Binding::StorageTexelBuffer(_) => BindingType::StorageTexelBuffer,
            Binding::UniformBuffer(_) => BindingType::UniformBuffer,
            Binding::StorageBuffer(_) => BindingType::StorageBuffer,
            Binding::InputAttachment(_) => BindingType::InputAttachment,
        }
    }
}

/// Descriptor for creating a bind group (resource descriptor set).
///
/// Bind groups collect related resources (textures, buffers, samplers) that shaders
/// access together. They correspond to Vulkan descriptor sets and must match the
/// layout expected by the target shader.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BindGroupDesc<'a> {
    /// Layout defining the types and binding points for this bind group
    pub layout: Handle<BindGroupLayout>,
    /// Actual resource bindings that must match the layout's requirements
    pub bindings: &'a [Binding],
}

/// Complete draw command description for graphics rendering pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct GraphicsDrawDesc<'a> {
    /// Graphics shader pipeline for shader execution
    pub shader: Handle<Shader>,
    /// Number of triangles to render (vertices = triangles * 3)
    pub triangles: u32,
    /// Starting offset in vertex buffer (in vertices, not bytes)
    pub vertex_offset: u32,
    /// Starting offset in index buffer (in indices, not bytes)
    pub index_offset: u32,
    /// Optional vertex buffer containing geometry data
    #[builder(into)]
    pub vertex_buffer: Option<Handle<Buffer>>,
    /// Optional index buffer for indexed rendering
    #[builder(into)]
    pub index_buffer: Option<Handle<Buffer>>,
    /// Resource bind groups for shader data access
    pub bind_groups: &'a [Handle<BindGroup>],
}

/// Complete draw command description for mesh rendering pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct MeshDrawDesc<'a> {
    /// Mesh shader pipeline for task and mesh shader execution
    pub shader: Handle<Shader>,
    /// Number of workgroups to dispatch in [x, y, z] dimensions
    #[builder(into)]
    pub workgroups: [u32; 3],
    /// Resource bind groups for shader data access
    pub bind_groups: &'a [Handle<BindGroup>],
}

impl GraphicsDrawDesc<'_> {
    pub fn new(
        shader: Handle<Shader>,
    ) -> Self {
        Self {
            shader,
            triangles: 0,
            vertex_offset: 0,
            index_offset: 0,
            vertex_buffer: None,
            index_buffer: None,
            bind_groups: &[],
        }
    }
}

impl MeshDrawDesc<'_> {
    pub fn new(
        shader: Handle<Shader>,
    ) -> Self {
        Self {
            shader,
            workgroups: [1, 1, 1],
            bind_groups: &[],
        }
    }
}

/// Descriptor for indirect indexed draw calls with GPU-driven count.
///
/// Used for GPU-driven rendering where draw commands and counts are stored
/// in GPU buffers, typically after GPU culling. Uses `vkCmdDrawIndexedIndirectCount`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct IndirectDrawDesc<'a> {
    /// Graphics shader pipeline for rendering
    pub shader: Handle<Shader>,
    /// Buffer containing draw commands (array of DrawIndexedIndirectCommand)
    pub draw_buffer: Handle<Buffer>,
    /// Byte offset into the draw buffer
    pub draw_offset: u64,
    /// Buffer containing the actual draw count (single u32)
    pub count_buffer: Handle<Buffer>,
    /// Byte offset into the count buffer
    pub count_offset: u64,
    /// Maximum number of draws to execute (safety limit)
    pub max_draw_count: u32,
    /// Size of each draw command in bytes (typically 20 for DrawIndexedIndirectCommand)
    pub stride: u32,
    /// Optional vertex buffer for indexed rendering
    #[builder(into)]
    pub vertex_buffer: Option<Handle<Buffer>>,
    /// Optional index buffer for indexed rendering
    #[builder(into)]
    pub index_buffer: Option<Handle<Buffer>>,
    /// Resource bind groups for shader data access
    pub bind_groups: &'a [Handle<BindGroup>],
}

impl Default for IndirectDrawDesc<'_> {
    fn default() -> Self {
        Self {
            shader: Handle::default(),
            draw_buffer: Handle::default(),
            draw_offset: 0,
            count_buffer: Handle::default(),
            count_offset: 0,
            max_draw_count: 0,
            stride: 20, // sizeof(VkDrawIndexedIndirectCommand)
            vertex_buffer: None,
            index_buffer: None,
            bind_groups: &[],
        }
    }
}

/// Descriptor for compute shader dispatch operations.
///
/// Defines how to execute a compute shader, including the number of workgroups
/// and resource bindings for data processing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ComputeDispatchDesc<'a> {
    /// Compute shader to execute
    pub shader: Handle<Shader>,
    /// Number of workgroups to dispatch in [x, y, z] dimensions
    pub workgroups: [u32; 3],
    /// Resource bind groups providing access to buffers and textures
    pub bind_groups: &'a [Handle<BindGroup>],
}

impl Default for ComputeDispatchDesc<'_> {
    fn default() -> Self {
        Self {
            shader: Handle::default(),
            workgroups: [1, 1, 1],
            bind_groups: &[],
        }
    }
}

/// Specifies a range of image subresources for operations like barriers.
///
/// Defines which mip levels and array layers of an image are affected by
/// synchronization barriers or layout transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ImageSubresourceRange {
    /// Which aspects of the image (color, depth, stencil) are included
    pub aspect_mask: ImageAspect,
    /// Range of mip levels (None = all levels)
    pub mip_range: Option<Range<usize>>,
    /// Range of array layers (None = all layers)
    pub layer_range: Option<Range<usize>>,
}

/// Configuration for buffer memory barriers.
///
/// Defines buffer-specific memory barrier parameters for GPU synchronization.
/// Provides chainable builder pattern for ergonomic configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, monarch_builder_macro::ChainableBuilder)]
pub struct BufferBarrier {
    /// Target buffer for the barrier
    pub buffer: Handle<Buffer>,
    /// Optional byte range within the buffer (None = entire buffer)
    pub range: Option<Range<usize>>,
    /// Source queue/dispatcher for ownership transfer
    pub src_dispatcher: Option<DispatcherTag>,
    /// Destination queue/dispatcher for ownership transfer
    pub dst_dispatcher: Option<DispatcherTag>,
}

/// Configuration for image memory barriers.
///
/// Defines image-specific memory barrier parameters for GPU synchronization.
/// Provides chainable builder pattern for ergonomic configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, monarch_builder_macro::ChainableBuilder)]
pub struct ImageBarrier {
    /// Target texture for the barrier
    pub texture: Handle<Texture>,
    /// Which parts of the image are affected
    pub subresource_range: ImageSubresourceRange,
    /// Source queue/dispatcher for ownership transfer
    pub src_dispatcher: Option<DispatcherTag>,
    /// Destination queue/dispatcher for ownership transfer
    pub dst_dispatcher: Option<DispatcherTag>,
}

/// Type of memory barrier for GPU synchronization.
///
/// Defines the scope and resources affected by a pipeline barrier,
/// ensuring proper ordering and memory coherency between operations.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BarrierType {
    /// Global memory barrier affecting all resources
    Global,
    /// Buffer-specific memory barrier
    Buffer(BufferBarrier),
    /// Image-specific memory barrier
    Image(ImageBarrier),
}

/// Complete barrier descriptor for GPU synchronization.
///
/// Combines barrier type, pipeline stage dependencies, and optional semaphore
/// signaling to coordinate GPU operations and ensure correct execution order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BarrierDesc {
    /// Type and scope of the memory barrier
    pub barrier_type: BarrierType,
    /// Pipeline stage that must complete before the barrier
    #[builder(into)]
    pub src_dependency: Option<BarrierDependency>,
    /// Pipeline stage that waits for the barrier to complete
    #[builder(into)]
    pub dst_dependency: Option<BarrierDependency>,
    /// Optional semaphore for cross-queue synchronization
    #[builder(into)]
    pub semaphore: Option<Handle<Semaphore>>,
}

impl Default for BarrierDesc {
    fn default() -> Self {
        Self {
            barrier_type: BarrierType::Global,
            src_dependency: None,
            dst_dependency: None,
            semaphore: None,
        }
    }
}

/// Barrier dependency enums for pipeline synchronization
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarrierDependency {
    None,
    ReadCommandBuffer,
    ReadIndirectBuffer,
    ReadIndexBuffer,
    ReadVertexBuffer,
    ReadVertexShaderUniformBuffer,
    ReadVertexShaderSampledImageOrTexelUniform,
    ReadVertexShader,
    ReadFragmentShaderUniformBuffer,
    ReadFragmentShaderSampledImageOrTexelUniform,
    ReadFragmentShaderColorInputAttachment,
    ReadFragmentShaderDepthStencilInputAttachment,
    ReadFragmentShader,
    ReadComputeShaderUniformBuffer,
    ReadComputeShaderSampledImageOrTexelUniform,
    ReadComputeShader,
    ReadTaskShaderUniformBuffer,
    ReadTaskShaderSampledImageOrTexelUniform,
    ReadTaskShader,
    ReadMeshShaderUniformBuffer,
    ReadMeshShaderSampledImageOrTexelUniform,
    ReadMeshShader,
    ReadShaderUniformBuffer,
    ReadShaderUniformBufferOrVertexBuffer,
    ReadShaderSampledImageOrTexelUniform,
    ReadShader,
    ReadColorAttachment,
    ReadColorAttachmentAdvancedBlending,
    ReadDepthStencilAttachment,
    ReadTransfer,
    ReadHost,
    WriteCommandBuffer,
    WriteVertexShader,
    WriteTaskShader,
    WriteMeshShader,
    WriteFragmentShader,
    WriteComputeShader,
    WriteAnyShader,
    WriteColorAttachment,
    WriteDepthStencilAttachment,
    WriteDepthAttachment,
    WriteStencilAttachment,
    WriteTransfer,
    WriteHost,
    WriteHostPreinitialized,
    ReadWriteColorAttachment,
    Present,
    General,
}


impl Default for ImageSubresourceRange {
    fn default() -> Self {
        Self {
            aspect_mask: ImageAspect::Color,
            mip_range: None,
            layer_range: None,
        }
    }
}

impl BindGroupDesc<'_> {
    /// Create a new BindGroupDesc with the specified layout and empty bindings.
    pub fn new(layout: Handle<BindGroupLayout>) -> Self {
        Self {
            layout,
            bindings: &[],
        }
    }
}
