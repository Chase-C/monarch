use ash::vk;
use std::error::Error;

use crate::render_pass::{ DrawDesc, BackendRenderPass };

use super::swapchain::VulkanFrame;

pub(crate) struct VulkanRenderPass<'a> {
    pub(crate) command_buffer: vk::CommandBuffer,
    pub(crate) frame:          VulkanFrame<'a>,
}

impl<'a> VulkanRenderPass<'a> {
    pub(crate) fn draw(
        &self,
        draw_desc: &DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
}

impl<'a> BackendRenderPass for VulkanRenderPass<'a> { }
