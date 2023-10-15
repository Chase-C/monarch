use ash::vk;
use std::error::Error;

use crate::render_pass::{ DrawDesc, BackendRenderPass };

pub(crate) struct VulkanRenderPass {
    pub(crate) command_buffer: vk::CommandBuffer,
}

impl VulkanRenderPass {
    pub(crate) fn draw(
        &self,
        draw_desc: &DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
}

impl BackendRenderPass for VulkanRenderPass { }
