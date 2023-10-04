use ash::vk;

use crate::allocate::allocation::Allocation;

use super::allocate::VulkanAllocator;

pub(crate) struct VkImage {
    pub(crate) image:      vk::Image,
    pub(crate) image_view: vk::ImageView,
    pub(crate) sampler:    Option<vk::Sampler>,
    pub(crate) allocation: Option<Allocation<VulkanAllocator>>,
}

pub(crate) struct VkBuffer {
    pub(crate) buffer:     vk::Buffer,
    pub(crate) allocation: Option<Allocation<VulkanAllocator>>,
    pub(crate) size:       u64,
    pub(crate) mapped_ptr: *mut u8,
}

pub(crate) struct VkFramebuffer {
    pub(crate) framebuffer: vk::Framebuffer,
}

pub(crate) struct VkBindGroupLayout {
    pub(crate) bind_group_layout: vk::DescriptorSetLayout,
}

pub(crate) struct VkBindGroup {
    pub(crate) bind_group: vk::DescriptorSet,
}

pub(crate) struct VkShader {
    pub(crate) pipeline: vk::Pipeline,
}
