use ash::vk;

use crate::allocate::allocation::Allocation;

use super::allocate::VulkanMemory;

pub(crate) struct VkTexture {
    pub(crate) image:           vk::Image,
    pub(crate) image_view:      vk::ImageView,
    pub(crate) format:          vk::Format,
    pub(crate) sampler:         Option<vk::Sampler>,
    pub(crate) allocation:      Option<Allocation<VulkanMemory>>,
    pub(crate) swapchain_image: bool,
}

pub(crate) struct VkBuffer {
    pub(crate) buffer:     vk::Buffer,
    pub(crate) allocation: Option<Allocation<VulkanMemory>>,
    pub(crate) size:       u64,
}

pub(crate) struct VkFramebuffer {
    pub(crate) framebuffer: vk::Framebuffer,
}

//pub(crate) struct VkBindGroupLayout<'a> {
pub(crate) struct VkBindGroupLayout {
    pub(crate) descriptor_set_layout: vk::DescriptorSetLayout,
    //pub(crate) layout_bindings:       Vec<vk::DescriptorSetLayoutBinding<'a>>,
    pub(crate) update_after_bind:     bool,
}

pub(crate) struct VkBindGroup {
    pub(crate) descriptor_pool: vk::DescriptorPool,
    pub(crate) descriptor_set:  vk::DescriptorSet,
}

pub(crate) struct VkShader {
    pub(crate) pipeline:        vk::Pipeline,
    pub(crate) pipeline_layout: vk::PipelineLayout,
    pub(crate) shader_modules:  Vec<vk::ShaderModule>,
}

pub(crate) type VkSemaphore = vk::Semaphore;
