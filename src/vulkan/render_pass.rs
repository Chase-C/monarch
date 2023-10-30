use std::error::Error;

use ash::vk;

use crate::render_pass::{ DrawDesc, BackendPassRenderer };

use super::frame::VulkanFrame;

pub(crate) struct VulkanPassRenderer<'a> {
    pub(crate) frame: &'a VulkanFrame<'a>,
}

impl<'a> VulkanPassRenderer<'a> {
    pub(crate) fn draw(
        &self,
        draw_desc: &DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.frame.resources.read().unwrap();
        let shader    = resources.shaders.get(draw_desc.shader.key).ok_or("Unable to find shader")?;

        unsafe {
            self.frame.device.cmd_bind_pipeline(
                self.frame.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader.pipeline,
            );

            /*
            self.frame.device.cmd_draw_indexed(
                self.frame.command_buffer,
                draw_desc.triangles * 3,
                1,
                0,
                0,
                0,
            );
            */

            self.frame.device.cmd_draw(
                self.frame.command_buffer,
                draw_desc.triangles * 3,
                1,
                0,
                0,
            );
        }

        Ok(())
    }
}

impl<'a> BackendPassRenderer for VulkanPassRenderer<'a> { }
