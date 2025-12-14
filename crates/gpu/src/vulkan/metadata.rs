use ash::vk;

use crate::allocate::allocation::Allocation;

use super::allocate::VulkanMemory;

// Define metadata structures (cold data only)
pub(crate) struct BufferMetadata {
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    pub(crate) _size: u64,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct TextureMetadata {
    pub(crate) _allocation: Option<Allocation<VulkanMemory>>,
    pub(crate) format: vk::Format,
    pub(crate) sampler: Option<vk::Sampler>,
    pub(crate) image: vk::Image,
    pub(crate) _debug_name: Option<String>,
    pub(crate) swapchain_image: bool,
}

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