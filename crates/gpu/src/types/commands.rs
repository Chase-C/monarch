use crate::types::{
    primitives::{Range, DispatcherTag},
    rendering::{ImageAspect},
    resources::{Handle, Shader, Buffer, BindGroup, Texture, Semaphore, BindGroupLayout},
    shaders::BindingType,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binding {
    Sampler(Handle<Texture>),
    CombinedImageSampler(Handle<Texture>),
    SampledImage(Handle<Texture>),
    StorageImage(Handle<Texture>),
    UniformTexelBuffer(Handle<Buffer>),
    StorageTexelBuffer(Handle<Buffer>),
    UniformBuffer(Handle<Buffer>),
    StorageBuffer(Handle<Buffer>),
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

#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BindGroupDesc {
    pub layout: Handle<BindGroupLayout>,
    #[builder(into)]
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DrawDesc {
    Graphics {
        shader: Handle<Shader>,
        triangles: u32,
        vertex_offset: u32,
        index_offset: u32,
        vertex_buffer: Option<Handle<Buffer>>,
        index_buffer: Option<Handle<Buffer>>,
        bind_groups: Vec<Handle<BindGroup>>,
    },
    Mesh {
        shader: Handle<Shader>,
        workgroups: [u32; 3],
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

#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ComputeDispatchDesc {
    pub shader: Handle<Shader>,
    pub workgroups: [u32; 3],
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSubresourceRange {
    pub aspect_mask: ImageAspect,
    pub mip_range: Option<Range<usize>>,
    pub layer_range: Option<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BarrierType {
    Global,
    Buffer {
        buffer: Handle<Buffer>,
        range: Option<Range<usize>>,
        src_dispatcher: Option<DispatcherTag>,
        dst_dispatcher: Option<DispatcherTag>,
    },
    Image {
        texture: Handle<Texture>,
        subresource_range: ImageSubresourceRange,
        src_dispatcher: Option<DispatcherTag>,
        dst_dispatcher: Option<DispatcherTag>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BarrierDesc {
    pub barrier_type: BarrierType,
    pub src_dependency: Option<BarrierDependency>,
    pub dst_dependency: Option<BarrierDependency>,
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