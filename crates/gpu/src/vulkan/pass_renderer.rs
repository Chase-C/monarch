use std::{error::Error, sync::Arc};

use ash::vk;

use crate::{monarch::PassRenderer, types};

use super::{VulkanApi, span::SpanShared};

pub struct VulkanPassRenderer {
    pub(crate) span: Arc<SpanShared>,
}

impl PassRenderer for VulkanPassRenderer {
    type A = VulkanApi;

    fn draw(
        &self,
        draw_desc: &types::GraphicsDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.span.dispatcher.device.device;

        unsafe {
            device.cmd_bind_pipeline(
                self.span.dispatch_span.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            // Bind descriptor sets if any
            for (set_index, bind_group_handle) in draw_desc.bind_groups.iter().enumerate() {
                let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();
                device.cmd_bind_descriptor_sets(
                    self.span.dispatch_span.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw_desc.shader.into(),
                    set_index as u32,
                    &[descriptor_set],
                    &[],
                );
            }

            if let Some(vertex_buffer) = draw_desc.vertex_buffer {
                // Look up vertex buffer from registry
                if let Some(vk_buffer) = self.span.dispatcher.device.resources.buffers
                    .with(vertex_buffer, |slot| slot.buffer)
                {
                    device.cmd_bind_vertex_buffers(
                        self.span.dispatch_span.command_buffer,
                        0,
                        &[vk_buffer],
                        &[0],
                    );
                }
            }

            if let Some(index_buffer) = draw_desc.index_buffer {
                // Look up index buffer from registry
                if let Some(vk_buffer) = self.span.dispatcher.device.resources.buffers
                    .with(index_buffer, |slot| slot.buffer)
                {
                    device.cmd_bind_index_buffer(
                        self.span.dispatch_span.command_buffer,
                        vk_buffer,
                        0,
                        vk::IndexType::UINT32,
                    );
                }

                device.cmd_draw_indexed(
                    self.span.dispatch_span.command_buffer,
                    draw_desc.triangles * 3,
                    1,
                    draw_desc.index_offset,
                    draw_desc.vertex_offset as _,
                    0,
                );
            } else {
                device.cmd_draw(
                    self.span.dispatch_span.command_buffer,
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
        let device = &self.span.dispatcher.device.device;

        unsafe {
            device.cmd_bind_pipeline(
                self.span.dispatch_span.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            // Bind descriptor sets if any
            for (set_index, bind_group_handle) in draw_desc.bind_groups.iter().enumerate() {
                let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();
                device.cmd_bind_descriptor_sets(
                    self.span.dispatch_span.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw_desc.shader.into(),
                    set_index as u32,
                    &[descriptor_set],
                    &[],
                );
            }

            // Use mesh shader extension to draw mesh tasks
            if let Some(mesh_ext) = &self.span.dispatcher.device.mesh_shader_ext {
                mesh_ext.cmd_draw_mesh_tasks(
                    self.span.dispatch_span.command_buffer,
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

    fn draw_indirect(
        &self,
        draw_desc: &types::IndirectDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.span.dispatcher.device.device;

        unsafe {
            device.cmd_bind_pipeline(
                self.span.dispatch_span.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            // Bind descriptor sets if any
            for (set_index, bind_group_handle) in draw_desc.bind_groups.iter().enumerate() {
                let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();
                device.cmd_bind_descriptor_sets(
                    self.span.dispatch_span.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    draw_desc.shader.into(),
                    set_index as u32,
                    &[descriptor_set],
                    &[],
                );
            }

            // Bind vertex buffer
            if let Some(vertex_buffer) = draw_desc.vertex_buffer {
                if let Some(vk_buffer) = self.span.dispatcher.device.resources.buffers
                    .with(vertex_buffer, |slot| slot.buffer)
                {
                    device.cmd_bind_vertex_buffers(
                        self.span.dispatch_span.command_buffer,
                        0,
                        &[vk_buffer],
                        &[0],
                    );
                }
            }

            // Bind index buffer
            if let Some(index_buffer) = draw_desc.index_buffer {
                if let Some(vk_buffer) = self.span.dispatcher.device.resources.buffers
                    .with(index_buffer, |slot| slot.buffer)
                {
                    device.cmd_bind_index_buffer(
                        self.span.dispatch_span.command_buffer,
                        vk_buffer,
                        0,
                        vk::IndexType::UINT32,
                    );
                }
            }

            // Get draw and count buffer handles from registry
            let draw_buffer = self.span.dispatcher.device.resources.buffers
                .with(draw_desc.draw_buffer, |slot| slot.buffer)
                .ok_or("Invalid draw buffer handle")?;
            let count_buffer = self.span.dispatcher.device.resources.buffers
                .with(draw_desc.count_buffer, |slot| slot.buffer)
                .ok_or("Invalid count buffer handle")?;

            // Issue indirect draw with count
            device.cmd_draw_indexed_indirect_count(
                self.span.dispatch_span.command_buffer,
                draw_buffer,
                draw_desc.draw_offset,
                count_buffer,
                draw_desc.count_offset,
                draw_desc.max_draw_count,
                draw_desc.stride,
            );
        }

        Ok(())
    }
}
