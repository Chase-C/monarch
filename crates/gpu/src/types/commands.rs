use crate::types::{
    primitives::{Range, DispatcherTag},
    rendering::{ImageAspect},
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
pub struct BindGroupDesc {
    /// Layout defining the types and binding points for this bind group
    pub layout: Handle<BindGroupLayout>,
    /// Actual resource bindings that must match the layout's requirements
    #[builder(into)]
    pub bindings: Vec<Binding>,
}

/// Draw command descriptor for rendering operations.
///
/// Specifies how to draw geometry, including shaders, vertex data, and resource bindings.
/// Graphics variant draws traditional geometry while Mesh variant uses mesh shaders.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DrawDesc {
    Graphics {
        /// Graphics shader pipeline for vertex and fragment processing
        shader: Handle<Shader>,
        /// Number of triangles to render (vertices = triangles * 3)
        triangles: u32,
        /// Starting offset in vertex buffer (in vertices, not bytes)
        vertex_offset: u32,
        /// Starting offset in index buffer (in indices, not bytes)
        index_offset: u32,
        /// Optional vertex buffer containing geometry data
        vertex_buffer: Option<Handle<Buffer>>,
        /// Optional index buffer for indexed rendering
        index_buffer: Option<Handle<Buffer>>,
        /// Resource bind groups for textures, uniforms, and other shader resources
        bind_groups: Vec<Handle<BindGroup>>,
    },
    Mesh {
        /// Mesh shader pipeline for task and mesh shader execution
        shader: Handle<Shader>,
        /// Number of workgroups to dispatch in [x, y, z] dimensions
        workgroups: [u32; 3],
        /// Resource bind groups for shader data access
        bind_groups: Vec<Handle<BindGroup>>,
    },
}

impl Default for DrawDesc {
    fn default() -> Self {
        Self::Graphics {
            shader: Handle::default(),
            triangles: 0,
            vertex_offset: 0,
            index_offset: 0,
            vertex_buffer: None,
            index_buffer: None,
            bind_groups: Vec::new(),
        }
    }
}

/// Descriptor for compute shader dispatch operations.
///
/// Defines how to execute a compute shader, including the number of workgroups
/// and resource bindings for data processing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ComputeDispatchDesc {
    /// Compute shader to execute
    pub shader: Handle<Shader>,
    /// Number of workgroups to dispatch in [x, y, z] dimensions
    pub workgroups: [u32; 3],
    /// Resource bind groups providing access to buffers and textures
    #[builder(into)]
    pub bind_groups: Vec<Handle<BindGroup>>,
}

impl Default for ComputeDispatchDesc {
    fn default() -> Self {
        Self {
            shader: Handle::default(),
            workgroups: [1, 1, 1],
            bind_groups: Vec::new(),
        }
    }
}

/// Specifies a range of image subresources for operations like barriers.
///
/// Defines which mip levels and array layers of an image are affected by
/// synchronization barriers or layout transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSubresourceRange {
    /// Which aspects of the image (color, depth, stencil) are included
    pub aspect_mask: ImageAspect,
    /// Range of mip levels (None = all levels)
    pub mip_range: Option<Range<usize>>,
    /// Range of array layers (None = all layers)
    pub layer_range: Option<Range<usize>>,
}

/// Type of memory barrier for GPU synchronization.
///
/// Defines the scope and resources affected by a pipeline barrier,
/// ensuring proper ordering and memory coherency between operations.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BarrierType {
    /// Global memory barrier affecting all resources
    Global,
    Buffer {
        /// Target buffer for the barrier
        buffer: Handle<Buffer>,
        /// Optional byte range within the buffer (None = entire buffer)
        range: Option<Range<usize>>,
        /// Source queue/dispatcher for ownership transfer
        src_dispatcher: Option<DispatcherTag>,
        /// Destination queue/dispatcher for ownership transfer
        dst_dispatcher: Option<DispatcherTag>,
    },
    Image {
        /// Target texture for the barrier
        texture: Handle<Texture>,
        /// Which parts of the image are affected
        subresource_range: ImageSubresourceRange,
        /// Source queue/dispatcher for ownership transfer
        src_dispatcher: Option<DispatcherTag>,
        /// Destination queue/dispatcher for ownership transfer
        dst_dispatcher: Option<DispatcherTag>,
    },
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
    pub src_dependency: Option<BarrierDependency>,
    /// Pipeline stage that waits for the barrier to complete
    pub dst_dependency: Option<BarrierDependency>,
    /// Optional semaphore for cross-queue synchronization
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
            mip_range: Some(Range {
                first: 0,
                length: 1,
            }),
            layer_range: Some(Range {
                first: 0,
                length: 1,
            }),
        }
    }
}

impl BindGroupDesc {
    /// Create a new BindGroupDesc with the specified layout and empty bindings.
    pub fn new(layout: Handle<BindGroupLayout>) -> Self {
        Self {
            layout,
            bindings: Vec::new(),
        }
    }
}