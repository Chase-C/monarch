use ash::{ vk, extensions::khr };

use std::{
    error::Error,
    sync::{ RwLock, Arc },
};

use crate::{
    monarch::{ MonarchFrame, FrameVariant },
    types::PassRendererDesc,
};

use super::{
    device::{ CommandPool, DeviceResources },
    pass_renderer::VulkanPassRenderer,
    swapchain::SwapchainImage,
};

pub(crate) struct VulkanFrame<'a> {
    pub(crate) device:         &'a ash::Device,
    pub(crate) resources:      &'a Arc<RwLock<DeviceResources>>,
    pub(crate) command_pool:   &'a mut CommandPool,
    pub(crate) command_buffer: vk::CommandBuffer,
    pub(crate) swapchain:      Option<SwapchainFrame<'a>>,
}

pub(crate) struct SwapchainFrame<'a> {
    pub(crate) swapchain:        &'a vk::SwapchainKHR,
    pub(crate) swapchain_loader: &'a khr::Swapchain,
    pub(crate) swapchain_image:  &'a SwapchainImage,
    pub(crate) present_queue:    vk::Queue,
}

impl<'a> VulkanFrame<'a> {
    pub(crate) fn begin_rendering(
        &self,
        desc: PassRendererDesc,
    ) -> Result<VulkanPassRenderer, Box<dyn Error>> {
        let bounds = desc.draw_area.bounds
            .map(|bounds| bounds.into())
            .or(self.swapchain.as_ref().map(|frame| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: frame.swapchain_image.image_extent,
            }))
            .ok_or("No given bounds")?;

        let viewport = desc.draw_area.viewport
            .map(|viewport| viewport.into())
            .or(self.swapchain.as_ref().map(|frame| vk::Viewport {
                x:         0.0,
                y:         0.0,
                width:     frame.swapchain_image.image_extent.width  as f32,
                height:    frame.swapchain_image.image_extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }))
            .ok_or("No given viewport")?;

        let scissor = desc.draw_area.scissor
            .map(|scissor| scissor.into())
            .or(self.swapchain.as_ref().map(|frame| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: frame.swapchain_image.image_extent,
            }))
            .ok_or("No given scissor")?;

        let resources = self.resources.read().unwrap();
        let color_attachments = desc.color_attachments.iter()
            .map(|attachment| {
                let image = resources.images.get(attachment.key)
                    .ok_or("Unable to find attachment image")?;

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
            //self.device.begin_command_buffer(self.command_buffer, &vk::CommandBufferBeginInfo::builder())?;
            self.device.cmd_begin_rendering(self.command_buffer, &rendering_info);
            self.device.cmd_set_viewport(self.command_buffer, 0, &[ viewport ]);
            self.device.cmd_set_scissor(self.command_buffer, 0, &[ scissor ]);
        }

        Ok(VulkanPassRenderer {
            frame: &self,
        })
    }

    pub(crate) fn end_rendering(
        &self,
        renderer: VulkanPassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.device.cmd_end_rendering(self.command_buffer);
        }

        Ok(())
    }

    pub(crate) fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        self.swapchain.as_ref().map(|frame| {
            let image_memory_barrier = vk::ImageMemoryBarrier2::builder()
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::NONE)
                .dst_stage_mask(vk::PipelineStageFlags2::NONE)
                .image(frame.swapchain_image.image)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    level_count: 1,
                    layer_count: 1,
                    ..Default::default()
                })
                .build();

            let barriers = [ image_memory_barrier ];
            let dependency_info = vk::DependencyInfo::builder()
                .image_memory_barriers(&barriers);

            unsafe {
                self.device.cmd_pipeline_barrier2(
                    self.command_buffer,
                    &dependency_info,
                );
            }
        });

        let resources       = self.resources.read().unwrap();
        let image_acquired  = resources.semaphores.get(self.command_pool.sync_objects.image_acquired.key).ok_or("Unable to find semaphore")?;
        let render_finished = resources.semaphores.get(self.command_pool.sync_objects.render_finished.key).ok_or("Unable to find semaphore")?;

        let wait_semaphores   = [ *image_acquired ];
        let wait_mask         = [ vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT ];
        let signal_semaphores = [ *render_finished ];

        unsafe {
            self.device.end_command_buffer(self.command_buffer)?;
            self.command_pool.primary_buffers.push(self.command_buffer);

            let command_buffers = [ self.command_buffer ];
            let submit_info = vk::SubmitInfo::builder()
                .wait_semaphores(&wait_semaphores)
                .wait_dst_stage_mask(&wait_mask)
                .command_buffers(&command_buffers)
                .signal_semaphores(&signal_semaphores)
                .build();

            self.device.queue_submit(
                self.command_pool.queue,
                &[ submit_info ],
                self.command_pool.sync_objects.in_flight_fence,
            )?;
        }

        self.swapchain.map(|frame| {
            let wait_semaphors = [ *render_finished ];
            let swapchains     = [ *frame.swapchain ];
            let image_indices  = [ frame.swapchain_image.image_index ];
            let present_info   = vk::PresentInfoKHR::builder()
                .wait_semaphores(&wait_semaphors) // &base.rendering_complete_semaphore)
                .swapchains(&swapchains)
                .image_indices(&image_indices);

            unsafe {
                frame.swapchain_loader
                    .queue_present(frame.present_queue, &present_info)
                    .unwrap();
            }
        });

        Ok(())
    }
}

impl<'a> TryFrom<&'a MonarchFrame<'a>> for &'a VulkanFrame<'a> {
    type Error = Box<dyn Error>;

    fn try_from(frame: &'a MonarchFrame<'a>) -> Result<Self, Self::Error> {
        match &frame.0 {
            FrameVariant::Vulkan(frame) => Ok(&frame),
            //_ => Err("frame is not a Vulkan frame".into()),
        }
    }
}

impl<'a> TryFrom<MonarchFrame<'a>> for VulkanFrame<'a> {
    type Error = Box<dyn Error>;

    fn try_from(frame: MonarchFrame<'a>) -> Result<Self, Self::Error> {
        match frame.0 {
            FrameVariant::Vulkan(frame) => Ok(frame),
            //_ => Err("frame is not a Vulkan frame".into()),
        }
    }
}
