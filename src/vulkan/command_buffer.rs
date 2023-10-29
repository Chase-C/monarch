/*
use std::{
    error::Error,
    sync::{ Arc, RwLock },
};

use ash::{ Device, vk };

use crate::{render_pass::PassRendererDesc, command_buffer::EndRenderingDesc};

use super::{
    device::DeviceResources,
    render_pass::VulkanPassRenderer,
    swapchain::VulkanFrame,
};

pub(crate) struct VulkanCommandBuffer<'a> {
    pub(crate) pool:   &'a mut VulkanCommandPool,
    pub(crate) buffer: vk::CommandBuffer,
}

pub(crate) struct VulkanCommandPool {
    pub(crate) device:          Device,
    pub(crate) queue:           vk::Queue,
    pub(crate) family_index:    u32,
    pub(crate) queue_index:     u32,
    pub(crate) command_pool:    vk::CommandPool,
    pub(crate) command_buffers: Vec<vk::CommandBuffer>,
    pub(crate) resources:       Arc<RwLock<DeviceResources>>,
}

impl VulkanCommandPool {
    pub(crate) fn begin_recording(&mut self) -> Result<VulkanCommandBuffer, Box<dyn Error>> {
        unsafe {
            self.device.reset_command_pool(self.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
        }

        let command_buffer = self.command_buffers.pop().unwrap_or_else(|| unsafe {
            self.device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::builder()
                .command_pool(self.command_pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1)
            ).unwrap()[0]
        });

        unsafe {
            self.device.begin_command_buffer(command_buffer, &vk::CommandBufferBeginInfo::builder())?;
        }

        Ok(VulkanCommandBuffer {
            pool:   self,
            buffer: command_buffer,
        })
    }

    pub(crate) fn end_recording(&mut self, buffer: vk::CommandBuffer) {
        self.command_buffers.push(buffer);
    }
}

impl<'a> VulkanCommandBuffer<'a> {
    pub(crate) fn begin_rendering(
        &self,
        desc: PassRendererDesc,
    ) -> Result<VulkanPassRenderer, Box<dyn Error>> {
        let frame: VulkanFrame = desc.frame.try_into()?;
        let bounds = desc.draw_area.bounds
            .map(|bounds| bounds.into())
            .unwrap_or_else(|| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: frame.swapchain_image.image_extent,
            });

        let viewport = desc.draw_area.viewport
            .map(|viewport| viewport.into())
            .unwrap_or_else(|| vk::Viewport {
                x:         0.0,
                y:         0.0,
                width:     frame.swapchain_image.image_extent.width  as f32,
                height:    frame.swapchain_image.image_extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            });

        let scissor = desc.draw_area.scissor
            .map(|scissor| scissor.into())
            .unwrap_or_else(|| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: frame.swapchain_image.image_extent,
            });

        let resources = self.pool.resources.read().unwrap();
        let color_attachments = desc.color_attachments.iter()
            .map(|attachment| {
                let image = resources.images.get(attachment.key)
                    .ok_or("Unable to find image")?;

                Ok(vk::RenderingAttachmentInfo {
                    image_view:   image.image_view,
                    image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
                    load_op:      vk::AttachmentLoadOp::CLEAR,
                    store_op:     vk::AttachmentStoreOp::STORE,
                    clear_value:  vk::ClearValue {
                        color: vk::ClearColorValue { float32: [ 0.0, 0.0, 0.0, 1.0 ] },
                    },
                    ..Default::default()
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        let mut rendering_info = vk::RenderingInfo::builder()
            .color_attachments(&color_attachments)
            .layer_count(1)
            .render_area(bounds);

        let attachment_info = if let Some(depth_stencil_attachment) = desc.depth_stencil_attachment {
            let image = resources.images.get(depth_stencil_attachment.key)
                .ok_or("Unable to find image")?;

            Some(vk::RenderingAttachmentInfo {
                image_view:   image.image_view,
                image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
                load_op:      vk::AttachmentLoadOp::CLEAR,
                store_op:     vk::AttachmentStoreOp::STORE,
                clear_value:  vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 },
                },
                ..Default::default()
            })
        } else {
            None
        };

        if let Some(attachment_info) = attachment_info.as_ref() {
            rendering_info = rendering_info
                .depth_attachment(attachment_info)
                .stencil_attachment(attachment_info);
        }

        unsafe {
            self.pool.device.begin_command_buffer(self.buffer, &vk::CommandBufferBeginInfo::builder())?;
            self.pool.device.cmd_begin_rendering(self.buffer, &rendering_info);
            self.pool.device.cmd_set_viewport(self.buffer, 0, &[ viewport ]);
            self.pool.device.cmd_set_scissor(self.buffer, 0, &[ scissor ]);
        }

        Ok(VulkanPassRenderer {
            command_buffer: self.buffer,
            frame,
        })
    }

    pub fn end_rendering(
        &mut self,
        desc: EndRenderingDesc,
    ) -> Result<(), Box<dyn Error>> {
        let pass_renderer: VulkanPassRenderer = desc.pass_renderer.try_into()?;
        //let resources = self.pool.resources.read().unwrap();
        //let frame_image = resources.images.get(pass_renderer.frame.swapchain_image.image_handle.key).ok_or("Unable to find image")?;

        let wait_semaphores   = [ pass_renderer.frame.sync_objects.image_acquired ];
        let wait_mask         = [ vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT ];
        let signal_semaphores = [ pass_renderer.frame.sync_objects.render_finished ];

        unsafe {
            self.pool.device.cmd_end_rendering(self.buffer);
            self.pool.device.end_command_buffer(self.buffer)?;
            self.pool.command_buffers.push(self.buffer);

            let command_buffers = [ self.buffer ];
            let submit_info = vk::SubmitInfo::builder()
                .wait_semaphores(&wait_semaphores)
                .wait_dst_stage_mask(&wait_mask)
                .command_buffers(&command_buffers)
                .signal_semaphores(&signal_semaphores)
                .build();

            self.pool.device
                .queue_submit(
                    self.pool.queue,
                    &[ submit_info ],
                    pass_renderer.frame.sync_objects.in_flight_fence,
                )?;

        }

        Ok(())
    }
}
*/
