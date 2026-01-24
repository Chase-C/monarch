use std::{error::Error, sync::Arc};

use ash::vk;

use crate::{gpu::PassRenderer, types};
use super::{VulkanApi, command_buffer::CommandBufferShared};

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
        let resources = self.command_buffer.device.resources.read().unwrap();
        let shader_metadata = resources.shaders
            .get(draw_desc.shader.data())
            .ok_or("Invalid shader handle")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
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

            let index_buffer_handle = draw_desc.index_buffer
                .unwrap_or(self.command_buffer.default_index_buffer);

            // Look up index buffer from registry
            let index_buffer_metadata = resources.buffers
                .get(index_buffer_handle.data())
                .ok_or("Invalid index buffer handle")?;

            device.cmd_bind_index_buffer(
                self.command_buffer.command_buffer,
                index_buffer_metadata.buffer,
                0,
                vk::IndexType::UINT32,
            );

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
        let resources = self.command_buffer.device.resources.read().unwrap();
        let shader_metadata = resources.shaders
            .get(draw_desc.shader.data())
            .ok_or("Invalid shader handle")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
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

            if let Some(index_buffer_handle) = draw_desc.index_buffer {
                let index_buffer_metadata = resources.buffers
                    .get(index_buffer_handle.data())
                    .ok_or("Invalid index buffer handle")?;

                device.cmd_bind_index_buffer(
                    self.command_buffer.command_buffer,
                    index_buffer_metadata.buffer,
                    0,
                    vk::IndexType::UINT32,
                );
            }

            let draw_buffer_metadata = resources.buffers
                .get(draw_desc.draw_buffer.data())
                .ok_or("Invalid draw buffer handle")?;

            let count_buffer_metadata = resources.buffers
                .get(draw_desc.count_buffer.data())
                .ok_or("Invalid count buffer handle")?;

            // Issue indirect draw with count
            device.cmd_draw_indexed_indirect_count(
                self.command_buffer.command_buffer,
                draw_buffer_metadata.buffer,
                draw_desc.draw_offset,
                count_buffer_metadata.buffer,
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
        let resources = self.command_buffer.device.resources.read().unwrap();
        let shader_metadata = resources.shaders
            .get(draw_desc.shader.data())
            .ok_or("Invalid shader handle")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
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
        let resources = self.command_buffer.device.resources.read().unwrap();
        let shader_metadata = resources.shaders
            .get(draw_desc.shader.data())
            .ok_or("Invalid shader handle")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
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
            let mesh_ext = self.command_buffer.device.mesh_shader_ext
                .as_ref()
                .ok_or("Mesh shader drawing requires VK_EXT_mesh_shader extension which is not loaded")?;

            let draw_buffer_metadata = resources.buffers
                .get(draw_desc.draw_buffer.data())
                .ok_or("Invalid draw buffer handle")?;

            let count_buffer_metadata = resources.buffers
                .get(draw_desc.count_buffer.data())
                .ok_or("Invalid count buffer handle")?;

            mesh_ext.cmd_draw_mesh_tasks_indirect_count(
                self.command_buffer.command_buffer,
                draw_buffer_metadata.buffer,
                draw_desc.draw_offset,
                count_buffer_metadata.buffer,
                draw_desc.count_offset,
                draw_desc.max_draw_count,
                draw_desc.stride,
            );
        }

        Ok(())
    }
}
