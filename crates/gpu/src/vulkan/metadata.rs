use ash::vk;

use super::allocate::VulkanMemory;
use crate::allocate::allocation::Allocation;

pub(crate) struct BufferMetadata {
    pub(crate) buffer: vk::Buffer,
    pub(crate) allocation: Allocation<VulkanMemory>,
    pub(crate) device_address: u64,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct TextureMetadata {
    pub(crate) image: vk::Image,
    pub(crate) image_view: vk::ImageView,
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    pub(crate) format: vk::Format,
    pub(crate) aspect_mask: vk::ImageAspectFlags,
    pub(crate) bindless_registered: bool,
    pub(crate) _debug_name: Option<String>,
    pub(crate) swapchain_image: bool,
}

pub(crate) struct ShaderMetadata {
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) shader_modules: Vec<vk::ShaderModule>,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct SemaphoreMetadata {
    pub(crate) semaphore: vk::Semaphore,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct SamplerMetadata {
    pub(crate) sampler: vk::Sampler,
    pub(crate) _debug_name: Option<String>,
}
