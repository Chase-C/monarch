use std::{error::Error, sync::Arc};

use ash::vk;

use crate::{monarch::PassRenderer, types};

use super::{VulkanApi, frame::FrameShared};

pub struct VulkanPassRenderer {
    pub(crate) frame: Arc<FrameShared>,
}

impl PassRenderer for VulkanPassRenderer {
    type A = VulkanApi;

    fn draw(
        &self,
        draw_desc: &types::GraphicsDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.frame.dispatcher.device.device;

        unsafe {
            device.cmd_bind_pipeline(
                self.frame.dispatch_frame.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            // Bind descriptor sets if any
            for (set_index, bind_group_handle) in draw_desc.bind_groups.iter().enumerate() {
                let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();
                device.cmd_bind_descriptor_sets(
                    self.frame.dispatch_frame.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw_desc.shader.into(),
                    set_index as u32,
                    &[descriptor_set],
                    &[],
                );
            }

            if let Some(vertex_buffer) = draw_desc.vertex_buffer {
                device.cmd_bind_vertex_buffers(
                    self.frame.dispatch_frame.command_buffer,
                    0,
                    &[vertex_buffer.into()],
                    &[0],
                );
            }

            if let Some(index_buffer) = draw_desc.index_buffer {
                device.cmd_bind_index_buffer(
                    self.frame.dispatch_frame.command_buffer,
                    index_buffer.into(),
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
                    draw_desc.vertex_offset as _,
                    0,
                );
            }
        }
        Ok(())
    }

    fn draw_mesh(
        &self,
        draw_desc: &types::MeshDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.frame.dispatcher.device.device;

        unsafe {
            device.cmd_bind_pipeline(
                self.frame.dispatch_frame.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            // Bind descriptor sets if any
            for (set_index, bind_group_handle) in draw_desc.bind_groups.iter().enumerate() {
                let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();
                device.cmd_bind_descriptor_sets(
                    self.frame.dispatch_frame.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw_desc.shader.into(),
                    set_index as u32,
                    &[descriptor_set],
                    &[],
                );
            }

            // Use mesh shader extension to draw mesh tasks
            if let Some(mesh_ext) = &self.frame.dispatcher.device.mesh_shader_ext {
                mesh_ext.cmd_draw_mesh_tasks(
                    self.frame.dispatch_frame.command_buffer,
                    draw_desc.workgroups[0],
                    draw_desc.workgroups[1],
                    draw_desc.workgroups[2],
                );
            } else {
                return Err(
                    "Mesh shader drawing requires VK_EXT_mesh_shader extension which is not loaded".into(),
                );
            }
        }

        Ok(())
    }
}
