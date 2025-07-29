use std::{error::Error, sync::Arc};

use ash::vk;

use crate::{monarch::PassRenderer, types::DrawDesc};

use super::{VulkanApi, frame::FrameShared};

pub struct VulkanPassRenderer {
    pub(crate) frame: Arc<FrameShared>,
}

impl PassRenderer for VulkanPassRenderer {
    type A = VulkanApi;

    fn draw(
        &self,
        draw_desc: &DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.frame.dispatcher.device.device;
        let resources = self.frame.dispatcher.device.resources.read().unwrap();

        match draw_desc {
            DrawDesc::Graphics {
                shader,
                triangles,
                vertex_offset,
                index_offset,
                vertex_buffer,
                index_buffer,
                bind_groups,
            } => {
                let shader_res = resources.shaders.get(shader.key).ok_or("Unable to find shader")?;

                unsafe {
                    device.cmd_bind_pipeline(
                        self.frame.dispatch_frame.command_buffer,
                        vk::PipelineBindPoint::GRAPHICS,
                        shader_res.pipeline,
                    );

                    // Bind descriptor sets if any
                    for (set_index, bind_group_handle) in bind_groups.iter().enumerate() {
                        let bind_group = resources
                            .bind_groups
                            .get(bind_group_handle.key)
                            .ok_or("Unable to find bind group")?;

                        device.cmd_bind_descriptor_sets(
                            self.frame.dispatch_frame.command_buffer,
                            vk::PipelineBindPoint::GRAPHICS,
                            shader_res.pipeline_layout,
                            set_index as u32,
                            &[bind_group.descriptor_set],
                            &[],
                        );
                    }

                    if let Some(vertex_buffer) = vertex_buffer {
                        let vertex_buffer = resources
                            .buffers
                            .get(vertex_buffer.key)
                            .ok_or("Unable to find vertex buffer")?;

                        device.cmd_bind_vertex_buffers(
                            self.frame.dispatch_frame.command_buffer,
                            0,
                            &[vertex_buffer.buffer],
                            &[0],
                        );
                    }

                    if let Some(index_buffer) = index_buffer {
                        let index_buffer = resources
                            .buffers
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
                            triangles * 3,
                            1,
                            *index_offset,
                            *vertex_offset as _,
                            0,
                        );
                    } else {
                        device.cmd_draw(
                            self.frame.dispatch_frame.command_buffer,
                            triangles * 3,
                            1,
                            *vertex_offset,
                            0,
                        );
                    }
                }
            },
            DrawDesc::Mesh {
                shader,
                workgroups,
                bind_groups,
            } => {
                let shader_res = resources.shaders.get(shader.key).ok_or("Unable to find shader")?;

                unsafe {
                    device.cmd_bind_pipeline(
                        self.frame.dispatch_frame.command_buffer,
                        vk::PipelineBindPoint::GRAPHICS,
                        shader_res.pipeline,
                    );

                    // Bind descriptor sets if any
                    for (set_index, bind_group_handle) in bind_groups.iter().enumerate() {
                        let bind_group = resources
                            .bind_groups
                            .get(bind_group_handle.key)
                            .ok_or("Unable to find bind group")?;

                        device.cmd_bind_descriptor_sets(
                            self.frame.dispatch_frame.command_buffer,
                            vk::PipelineBindPoint::GRAPHICS,
                            shader_res.pipeline_layout,
                            set_index as u32,
                            &[bind_group.descriptor_set],
                            &[],
                        );
                    }

                    // Use mesh shader extension to draw mesh tasks
                    if let Some(mesh_ext) = &self.frame.dispatcher.device.mesh_shader_ext {
                        mesh_ext.cmd_draw_mesh_tasks(
                            self.frame.dispatch_frame.command_buffer,
                            workgroups[0],
                            workgroups[1],
                            workgroups[2],
                        );
                    } else {
                        return Err(
                            "Mesh shader drawing requires VK_EXT_mesh_shader extension which is not loaded".into(),
                        );
                    }
                }
            },
        }

        Ok(())
    }
}
