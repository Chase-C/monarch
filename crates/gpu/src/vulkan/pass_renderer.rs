use ash::vk;

use super::{VulkanApi, instance::DeviceContext};
use crate::{gpu::PassRenderer, types};

pub struct VulkanPassRenderer<'cmd> {
    pub(crate) context: &'cmd DeviceContext,
    pub(crate) command_buffer: vk::CommandBuffer,
    pub(crate) default_index_buffer: types::Handle<types::Buffer>,
}

impl PassRenderer for VulkanPassRenderer<'_> {
    type A = VulkanApi;

    fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), types::RecordError> {
        let device = &self.context.handles.device;
        let resources = self.context.resources.read().expect("resource registry lock poisoned");
        let shader_metadata = resources
            .shaders
            .get(draw_desc.shader.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            })?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer,
                    self.context.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            let index_buffer_handle = draw_desc.index_buffer.unwrap_or(self.default_index_buffer);

            // Look up index buffer from registry
            let index_buffer_metadata = resources
                .buffers
                .get(index_buffer_handle.data())
                .and_then(Option::as_ref)
                .ok_or(types::RecordError::InvalidHandle {
                    kind: types::ResourceKind::Buffer,
                })?;

            device.cmd_bind_index_buffer(
                self.command_buffer,
                index_buffer_metadata.buffer,
                0,
                vk::IndexType::UINT32,
            );

            device.cmd_draw_indexed(
                self.command_buffer,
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
    ) -> Result<(), types::RecordError> {
        let device = &self.context.handles.device;
        let resources = self.context.resources.read().expect("resource registry lock poisoned");
        let shader_metadata = resources
            .shaders
            .get(draw_desc.shader.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            })?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer,
                    self.context.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            if let Some(index_buffer_handle) = draw_desc.index_buffer {
                let index_buffer_metadata = resources
                    .buffers
                    .get(index_buffer_handle.data())
                    .and_then(Option::as_ref)
                    .ok_or(types::RecordError::InvalidHandle {
                        kind: types::ResourceKind::Buffer,
                    })?;

                device.cmd_bind_index_buffer(
                    self.command_buffer,
                    index_buffer_metadata.buffer,
                    0,
                    vk::IndexType::UINT32,
                );
            }

            let draw_buffer_metadata = resources
                .buffers
                .get(draw_desc.draw_buffer.data())
                .and_then(Option::as_ref)
                .ok_or(types::RecordError::InvalidHandle {
                    kind: types::ResourceKind::Buffer,
                })?;

            let count_buffer_metadata = resources
                .buffers
                .get(draw_desc.count_buffer.data())
                .and_then(Option::as_ref)
                .ok_or(types::RecordError::InvalidHandle {
                    kind: types::ResourceKind::Buffer,
                })?;

            // Issue indirect draw with count
            device.cmd_draw_indexed_indirect_count(
                self.command_buffer,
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
    ) -> Result<(), types::RecordError> {
        let device = &self.context.handles.device;
        let resources = self.context.resources.read().expect("resource registry lock poisoned");
        let shader_metadata = resources
            .shaders
            .get(draw_desc.shader.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            })?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer,
                    self.context.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            // Use mesh shader extension to draw mesh tasks
            if let Some(mesh_ext) = &self.context.handles.mesh_shader_ext {
                mesh_ext.cmd_draw_mesh_tasks(
                    self.command_buffer,
                    draw_desc.workgroups[0],
                    draw_desc.workgroups[1],
                    draw_desc.workgroups[2],
                );
            } else {
                return Err(types::RecordError::MissingMeshShaderExtension);
            }
        }

        Ok(())
    }

    fn draw_mesh_indirect(
        &self,
        draw_desc: &types::MeshIndirectDrawDesc,
    ) -> Result<(), types::RecordError> {
        let device = &self.context.handles.device;
        let resources = self.context.resources.read().expect("resource registry lock poisoned");
        let shader_metadata = resources
            .shaders
            .get(draw_desc.shader.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            })?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = draw_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer,
                    self.context.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            // Use mesh shader extension to draw mesh tasks
            let mesh_ext = self
                .context
                .handles
                .mesh_shader_ext
                .as_ref()
                .ok_or(types::RecordError::MissingMeshShaderExtension)?;

            let draw_buffer_metadata = resources
                .buffers
                .get(draw_desc.draw_buffer.data())
                .and_then(Option::as_ref)
                .ok_or(types::RecordError::InvalidHandle {
                    kind: types::ResourceKind::Buffer,
                })?;

            let count_buffer_metadata = resources
                .buffers
                .get(draw_desc.count_buffer.data())
                .and_then(Option::as_ref)
                .ok_or(types::RecordError::InvalidHandle {
                    kind: types::ResourceKind::Buffer,
                })?;

            mesh_ext.cmd_draw_mesh_tasks_indirect_count(
                self.command_buffer,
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
