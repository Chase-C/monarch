use ash::vk;

use crate::allocate::allocation::Allocation;
use super::allocate::VulkanMemory;

pub(crate) struct BufferMetadata {
    pub(crate) buffer: vk::Buffer,
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    pub(crate) size: u64,
    pub(crate) debug_name: Option<String>,
}

pub(crate) struct ShaderMetadata {
    pub(crate) shader_modules: Vec<vk::ShaderModule>,
    pub(crate) _debug_name: Option<String>,
}

pub(crate) struct SemaphoreMetadata {
    pub(crate) _debug_name: Option<String>,
}
