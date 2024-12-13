use ash::vk;

use std::{
    error::Error,
    sync::Arc,
};

use crate::{
    Api,
    RawFrame,
    types,
};

use super::{
    dispatcher::{ DispatcherShared, VulkanDispatchFrame },
    pass_renderer::VulkanPassRenderer,
    swapchain::{ SwapchainImage, SwapchainShared },
    VulkanApi
};

pub struct VulkanFrame {
    pub(crate) shared: Arc<FrameShared>,
}

pub(crate) struct FrameShared {
    pub(crate) dispatcher:     Arc<DispatcherShared>,
    pub(crate) dispatch_frame: VulkanDispatchFrame,
    pub(crate) queue:          vk::Queue,
    pub(crate) swapchain_opt:  Option<SwapchainFrame>,
}

pub(crate) struct SwapchainFrame {
    pub(crate) swapchain:       Arc<SwapchainShared>,
    pub(crate) swapchain_image: SwapchainImage,
}

impl RawFrame for VulkanFrame {
    type A = VulkanApi;

    fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<<Self::A as Api>::PassRenderer, Box<dyn Error>> {
        let device = &self.shared.dispatcher.device.device;
        let bounds = desc.draw_area.bounds
            .map(|bounds| bounds.into())
            .or(self.shared.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or("No given bounds")?;

        let viewport = desc.draw_area.viewport
            .map(|viewport| viewport.into())
            .or(self.shared.swapchain_opt.as_ref().map(|swap| vk::Viewport {
                x:         0.0,
                y:         0.0,
                width:     swap.swapchain_image.image_extent.width  as f32,
                height:    swap.swapchain_image.image_extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }))
            .ok_or("No given viewport")?;

        let scissor = desc.draw_area.scissor
            .map(|scissor| scissor.into())
            .or(self.shared.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or("No given scissor")?;

        let resources = self.shared.dispatcher.device.resources.read().unwrap();
        let color_attachments = desc.color_attachments.iter()
            .map(|attachment| {
                let texture = resources.textures.get(attachment.key)
                    .ok_or("Unable to find attachment image")?;

                Ok(vk::RenderingAttachmentInfo {
                    image_view:   texture.image_view,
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

        let mut rendering_info = vk::RenderingInfo::default()
            .color_attachments(&color_attachments)
            .layer_count(1)
            .render_area(bounds);

        let attachment_info = if let Some(depth_stencil_attachment) = desc.depth_stencil_attachment {
            let texture = resources.textures.get(depth_stencil_attachment.key)
                .ok_or("Unable to find image")?;

            Some(vk::RenderingAttachmentInfo {
                image_view:   texture.image_view,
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
            device.cmd_begin_rendering(self.shared.dispatch_frame.command_buffer, &rendering_info);
            device.cmd_set_viewport(self.shared.dispatch_frame.command_buffer, 0, &[ viewport ]);
            device.cmd_set_scissor(self.shared.dispatch_frame.command_buffer, 0, &[ scissor ]);
        }

        Ok(VulkanPassRenderer { frame: self.shared.clone() })
    }

    fn end_rendering(
        &self,
        _renderer: <Self::A as Api>::PassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.shared.dispatcher.device.device.cmd_end_rendering(self.shared.dispatch_frame.command_buffer);
        }

        Ok(())
    }

    fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        self.shared.swapchain_opt.as_ref().map(|swap| {
            let image_memory_barrier = vk::ImageMemoryBarrier2::default()
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::NONE)
                .dst_stage_mask(vk::PipelineStageFlags2::NONE)
                .image(swap.swapchain_image.image)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    level_count: 1,
                    layer_count: 1,
                    ..Default::default()
                });

            let barriers = [ image_memory_barrier ];
            let dependency_info = vk::DependencyInfo::default()
                .image_memory_barriers(&barriers);

            unsafe {
                self.shared.dispatcher.device.device.cmd_pipeline_barrier2(
                    self.shared.dispatch_frame.command_buffer,
                    &dependency_info,
                );
            }
        });

        let resources       = self.shared.dispatcher.device.resources.read().unwrap();
        let image_acquired  = resources.semaphores.get(self.shared.dispatch_frame.sync_objects.image_acquired.key).ok_or("Unable to find semaphore")?;
        let render_finished = resources.semaphores.get(self.shared.dispatch_frame.sync_objects.render_finished.key).ok_or("Unable to find semaphore")?;

        let wait_semaphores   = [ *image_acquired ];
        let wait_mask         = [ vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT ];
        let signal_semaphores = [ *render_finished ];

        unsafe {
            self.shared.dispatcher.device.device.end_command_buffer(self.shared.dispatch_frame.command_buffer)?;
            let command_buffers = [ self.shared.dispatch_frame.command_buffer ];
            let submit_info = vk::SubmitInfo::default()
                .wait_semaphores(&wait_semaphores)
                .wait_dst_stage_mask(&wait_mask)
                .command_buffers(&command_buffers)
                .signal_semaphores(&signal_semaphores);

            self.shared.dispatcher.device.device.queue_submit(
                self.shared.queue,
                &[ submit_info ],
                self.shared.dispatch_frame.sync_objects.in_flight_fence,
            )?;
        }

        self.shared.swapchain_opt.as_ref().map(|swap| {
            let wait_semaphors = [ *render_finished ];
            let swapchains     = [ swap.swapchain.swapchain ];
            let image_indices  = [ swap.swapchain_image.image_index ];
            let present_info   = vk::PresentInfoKHR::default()
                .wait_semaphores(&wait_semaphors) // &base.rendering_complete_semaphore)
                .swapchains(&swapchains)
                .image_indices(&image_indices);

            unsafe {
                swap.swapchain.swapchain_loader
                    .queue_present(self.shared.queue, &present_info)
                    .unwrap();
            }

            swap.swapchain.push_image(swap.swapchain_image).unwrap();
        });

        let mut frames = self.shared.dispatcher.frames.write().unwrap();
        frames.push_back(self.shared.dispatch_frame);

        Ok(())
    }

    fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture> {
        self.shared.swapchain_opt.as_ref()
            .map(|swap| swap.swapchain_image.image_handle)
            .unwrap()
    }

    fn transfer_ownership(
        &self,
        transfer: types::OwnerhshipTransfer,
    ) -> Result<types::OwnershipTransfer, Box<dyn Error>> {
        self.internal.transfer_ownership(transfer)
    }
}

impl VulkanFrame {
    fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.shared.dispatcher.device.resources.read().unwrap();
        let texture   = resources.textures.get(upload_desc.texture.key).unwrap();

        let mut barrier = vk::ImageMemoryBarrier::default()
            .image(texture.image)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });

        barrier = barrier
            .src_access_mask(vk::AccessFlags::empty())
            .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL);

        unsafe {
            self.shared.dispatcher.device.device.cmd_pipeline_barrier(
                self.shared.dispatch_frame.command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[ barrier ],
            );
        }

        let mut region = vk::BufferImageCopy::default()
            .buffer_offset(0)
            .buffer_row_length(0)
            .buffer_image_height(0)
            .image_subresource(vk::ImageSub);
    }
}
