use std::error::Error;

use ash::vk;

use crate::{
    monarch::MonarchPassRenderer,
    types::DrawDesc,
};

use super::frame::VulkanFrame;

pub(crate) struct VulkanPassRenderer<'a> {
    pub(crate) frame: &'a VulkanFrame<'a>,
}

impl<'a> MonarchPassRenderer<'a> for VulkanPassRenderer<'a> {
    fn draw(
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

            if let Some(vertex_buffer) = draw_desc.vertex_buffer {
                let vertex_buffer = resources.buffers
                    .get(vertex_buffer.key)
                    .ok_or("Unable to find vertex buffer")?;

                self.frame.device.cmd_bind_vertex_buffers(
                    self.frame.command_buffer,
                    0,
                    &[ vertex_buffer.buffer ],
                    &[ 0 ],
                );
            }

            if let Some(index_buffer) = draw_desc.index_buffer {
                let index_buffer = resources.buffers
                    .get(index_buffer.key)
                    .ok_or("Unable to find index buffer")?;

                self.frame.device.cmd_bind_index_buffer(
                    self.frame.command_buffer,
                    index_buffer.buffer,
                    0,
                    vk::IndexType::UINT32,
                );

                self.frame.device.cmd_draw_indexed(
                    self.frame.command_buffer,
                    draw_desc.triangles * 3,
                    1,
                    draw_desc.index_offset,
                    draw_desc.vertex_offset as _,
                    0,
                );
            } else {
                self.frame.device.cmd_draw(
                    self.frame.command_buffer,
                    draw_desc.triangles * 3,
                    1,
                    draw_desc.vertex_offset,
                    0,
                );
            }
        }

        Ok(())
    }
}
