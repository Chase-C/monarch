use std::{error::Error, sync::Arc};

use ash::vk;

use crate::{monarch::PassRenderer, types};

use super::{VulkanApi, span::CommandBufferShared};

pub struct VulkanPassRenderer {
    pub(crate) command_buffer: Arc<CommandBufferShared>,
}

impl PassRenderer for VulkanPassRenderer {
    type A = VulkanApi;

    fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.command_buffer.device.device;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer.command_buffer,
                    self.command_buffer.device.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            let index_buffer = draw_desc.index_buffer.unwrap_or(self.command_buffer.default_index_buffer);
            // Look up index buffer from registry
            if let Some(vk_buffer) = self.command_buffer.device.resources.buffers
                .get(&index_buffer.data())
                .map(|slot| slot.buffer)
            {
                device.cmd_bind_index_buffer(
                    self.command_buffer.command_buffer,
                    vk_buffer,
                    0,
                    vk::IndexType::UINT32,
                );
            } else {
                return Err("Invalid index buffer handle".into());
            }

            device.cmd_draw_indexed(
                self.command_buffer.command_buffer,
                draw_desc.index_count,
                1,
                draw_desc.index_offset,
                draw_desc.vertex_offset as _,
                0,
            );
        }

        Ok(())
    }

    fn draw_indirect(
        &self,
        draw_desc: &types::IndirectDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.command_buffer.device.device;
        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer.command_buffer,
                    self.command_buffer.device.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            // Bind index buffer
            if let Some(index_buffer) = draw_desc.index_buffer {
                if let Some(vk_buffer) = self.command_buffer.device.resources.buffers
                    .get(&index_buffer.data())
                    .map(|slot| slot.buffer)
                {
                    device.cmd_bind_index_buffer(
                        self.command_buffer.command_buffer,
                        vk_buffer,
                        0,
                        vk::IndexType::UINT32,
                    );
                }
            }

            // Get draw and count buffer handles from registry
            let draw_buffer = self.command_buffer.device.resources.buffers
                .get(&draw_desc.draw_buffer.data())
                .map(|slot| slot.buffer)
                .ok_or("Invalid draw buffer handle")?;

            let count_buffer = self.command_buffer.device.resources.buffers
                .get(&draw_desc.count_buffer.data())
                .map(|slot| slot.buffer)
                .ok_or("Invalid draw buffer handle")?;

            // Issue indirect draw with count
            device.cmd_draw_indexed_indirect_count(
                self.command_buffer.command_buffer,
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

    fn draw_mesh(
        &self,
        draw_desc: &types::MeshDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.command_buffer.device.device;
        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer.command_buffer,
                    self.command_buffer.device.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            // Use mesh shader extension to draw mesh tasks
            if let Some(mesh_ext) = &self.command_buffer.device.mesh_shader_ext {
                mesh_ext.cmd_draw_mesh_tasks(
                    self.command_buffer.command_buffer,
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

    fn draw_mesh_indirect(
        &self,
        draw_desc: &types::MeshIndirectDrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.command_buffer.device.device;
        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                draw_desc.shader.into(),
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer.command_buffer,
                    self.command_buffer.device.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            // Use mesh shader extension to draw mesh tasks
            if let Some(mesh_ext) = &self.command_buffer.device.mesh_shader_ext {
                mesh_ext.cmd_draw_mesh_tasks_indirect_count(
                    self.command_buffer.command_buffer,
                    self.command_buffer.device.resources.buffers
                        .get(&draw_desc.draw_buffer.data())
                        .map(|slot| slot.buffer)
                        .ok_or("Invalid draw buffer handle")?,
                    draw_desc.draw_offset,
                    self.command_buffer.device.resources.buffers
                        .get(&draw_desc.count_buffer.data())
                        .map(|slot| slot.buffer)
                        .ok_or("Invalid count buffer handle")?,
                    draw_desc.count_offset,
                    draw_desc.max_draw_count,
                    draw_desc.stride,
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
