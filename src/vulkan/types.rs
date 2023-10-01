use ash::vk;

use crate::allocate::allocation::Allocation;

use super::allocate::VulkanAllocator;

pub struct VkImage {
    pub image:      vk::Image,
    pub image_view: vk::ImageView,
    pub sampler:    Option<vk::Sampler>,
    pub allocation: Option<Allocation<VulkanAllocator>>,
}

pub struct VkBuffer {
    pub buffer:     vk::Buffer,
    pub allocation: Option<Allocation<VulkanAllocator>>,
    pub size:       u64,
    pub mapped_ptr: *mut u8,
}

pub struct VkShader {
    pub pipeline: vk::Pipeline,
}
