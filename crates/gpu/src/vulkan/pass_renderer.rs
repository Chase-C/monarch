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
                let vk_pipeline: vk::Pipeline = (*shader).into();
                let pipeline_layout: vk::PipelineLayout = (*shader).into();

                unsafe {
                    device.cmd_bind_pipeline(
                        self.frame.dispatch_frame.command_buffer,
                        vk::PipelineBindPoint::GRAPHICS,
                        vk_pipeline,
                    );

                    // Bind descriptor sets if any
                    for (set_index, bind_group_handle) in bind_groups.iter().enumerate() {
                        let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();

                        device.cmd_bind_descriptor_sets(
                            self.frame.dispatch_frame.command_buffer,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipeline_layout,
                            set_index as u32,
                            &[descriptor_set],
                            &[],
                        );
                    }

                    if let Some(vertex_buffer) = vertex_buffer {
                        let vk_vertex_buffer: vk::Buffer = (*vertex_buffer).into();

                        device.cmd_bind_vertex_buffers(
                            self.frame.dispatch_frame.command_buffer,
                            0,
                            &[vk_vertex_buffer],
                            &[0],
                        );
                    }

                    if let Some(index_buffer) = index_buffer {
                        let vk_index_buffer: vk::Buffer = (*index_buffer).into();

                        device.cmd_bind_index_buffer(
                            self.frame.dispatch_frame.command_buffer,
                            vk_index_buffer,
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
                let vk_pipeline: vk::Pipeline = (*shader).into();
                let pipeline_layout: vk::PipelineLayout = (*shader).into();

                unsafe {
                    device.cmd_bind_pipeline(
                        self.frame.dispatch_frame.command_buffer,
                        vk::PipelineBindPoint::GRAPHICS,
                        vk_pipeline,
                    );

                    // Bind descriptor sets if any
                    for (set_index, bind_group_handle) in bind_groups.iter().enumerate() {
                        let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();

                        device.cmd_bind_descriptor_sets(
                            self.frame.dispatch_frame.command_buffer,
                            vk::PipelineBindPoint::GRAPHICS,
                            pipeline_layout,
                            set_index as u32,
                            &[descriptor_set],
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
