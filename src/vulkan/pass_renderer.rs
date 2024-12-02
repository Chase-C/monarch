use std::{
    error::Error,
    sync::Arc,
};

use ash::vk;

use crate::{
    monarch::PassRenderer,
    types::DrawDesc,
};

use super::{
    frame::FrameShared,
    VulkanApi,
};

pub struct VulkanPassRenderer {
    pub(crate) frame: Arc<FrameShared>,
}

impl PassRenderer for VulkanPassRenderer {
    type A = VulkanApi;

    fn draw(
        &self,
        draw_desc: &DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device    = &self.frame.dispatcher.device.device;
        let resources = self.frame.dispatcher.device.resources.read().unwrap();
        let shader    = resources.shaders.get(draw_desc.shader.key).ok_or("Unable to find shader")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.frame.dispatch_frame.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader.pipeline,
            );

            if let Some(vertex_buffer) = draw_desc.vertex_buffer {
                let vertex_buffer = resources.buffers
                    .get(vertex_buffer.key)
                    .ok_or("Unable to find vertex buffer")?;

                device.cmd_bind_vertex_buffers(
                    self.frame.dispatch_frame.command_buffer,
                    0,
                    &[ vertex_buffer.buffer ],
                    &[ 0 ],
                );
            }

            if let Some(index_buffer) = draw_desc.index_buffer {
                let index_buffer = resources.buffers
                    .get(index_buffer.key)
                    .ok_or("Unable to find index buffer")?;

                device.cmd_bind_index_buffer(
                    self.frame.dispatch_frame.command_buffer,
                    index_buffer.buffer,
                    0,
                    vk::IndexType::UINT32,
                );

                device.cmd_draw_indexed(
                    self.frame.dispatch_frame.command_buffer,
                    draw_desc.triangles * 3,
                    1,
                    draw_desc.index_offset,
                    draw_desc.vertex_offset as _,
                    0,
                );
            } else {
                device.cmd_draw(
                    self.frame.dispatch_frame.command_buffer,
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
