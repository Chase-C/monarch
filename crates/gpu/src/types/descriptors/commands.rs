use crate::types::{
    primitives::{Range, DispatcherTag},
    graphics::{ImageAspect},
    handles::{Handle, Shader, Buffer, BindGroup, Texture, Semaphore},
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
    pub(crate) fn get_type(&self) -> crate::types::graphics::BindingType {
        use crate::types::graphics::BindingType;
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BindGroupDesc {
    pub layout: Handle<crate::types::handles::BindGroupLayout>,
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComputeDispatchDesc {
    pub shader: Handle<Shader>,
    pub workgroups: [u32; 3],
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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