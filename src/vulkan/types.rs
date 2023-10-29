use ash::vk;

use crate::allocate::allocation::Allocation;

use super::allocate::VulkanAllocator;

pub(crate) struct VkImage {
    pub(crate) image:      vk::Image,
    pub(crate) image_view: vk::ImageView,
    pub(crate) format:     vk::Format,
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
    pub(crate) descriptor_set_layout: vk::DescriptorSetLayout,
    pub(crate) layout_bindings:       Vec<vk::DescriptorSetLayoutBinding>,
    pub(crate) update_after_bind:     bool,
}

pub(crate) struct VkBindGroup {
    pub(crate) descriptor_pool: vk::DescriptorPool,
    pub(crate) descriptor_set:  vk::DescriptorSet,
}

pub(crate) struct VkShader {
    pub(crate) pipeline: vk::Pipeline,
}

pub(crate) type VkSemaphore = vk::Semaphore;
