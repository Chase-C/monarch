use ash::vk;

// Note: BufferMetadata and TextureMetadata have been moved to registry.rs
// as BufferSlot and TextureSlot for the bindless resource system.

pub(crate) struct ShaderMetadata {
    pub(crate) shader_modules: Vec<vk::ShaderModule>,
    pub(crate) pipeline_layout: vk::PipelineLayout,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct BindGroupLayoutMetadata {
    pub(crate) descriptor_counts: Vec<u32>,
    pub(crate) update_after_bind: bool,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct BindGroupMetadata {
    pub(crate) descriptor_pool: vk::DescriptorPool,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct SemaphoreMetadata {
    pub(crate) _debug_name: Option<String>,
}