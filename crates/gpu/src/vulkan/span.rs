use ash::vk;

use std::{
    error::Error,
    sync::{Arc, RwLock},
};

use crate::{Api, Span, types, temp_allocator};

use super::{
    VulkanApi,
    dispatcher::{DispatcherShared, VulkanDispatchSpan},
    pass_renderer::VulkanPassRenderer,
    swapchain::{SwapchainImage, SwapchainShared},
    conversion::VkBarrierDependency,
};

pub struct VulkanSpan {
    pub(crate) shared: Arc<SpanShared>,
}

pub(crate) struct SpanShared {
    pub(crate) dispatcher: Arc<DispatcherShared>,
    pub(crate) dispatch_span: VulkanDispatchSpan,
    pub(crate) queue: vk::Queue,
    pub(crate) signal_semaphores: RwLock<Vec<vk::Semaphore>>,
    pub(crate) wait_semaphores: RwLock<Vec<vk::Semaphore>>,
    pub(crate) temp_allocator: RwLock<temp_allocator::TempAllocator>,
    pub(crate) swapchain_opt: Option<SwapchainSpan>,
}

pub(crate) struct SwapchainSpan {
    pub(crate) swapchain: Arc<SwapchainShared>,
    pub(crate) swapchain_image: SwapchainImage,
}

impl Span for VulkanSpan {
    type A = VulkanApi;

    fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<<Self::A as Api>::PassRenderer, Box<dyn Error>> {
        let device = &self.shared.dispatcher.device.device;
        let bounds = desc
            .draw_area
            .bounds
            .map(|bounds| bounds.into())
            .or(self.shared.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or("No given bounds")?;

        let viewport = desc
            .draw_area
            .viewport
            .map(|viewport| viewport.into())
            .or(self.shared.swapchain_opt.as_ref().map(|swap| vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: swap.swapchain_image.image_extent.width as f32,
                height: swap.swapchain_image.image_extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }))
            .ok_or("No given viewport")?;

        let scissor = desc
            .draw_area
            .scissor
            .map(|scissor| scissor.into())
            .or(self.shared.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or("No given scissor")?;

        let color_attachments = desc
            .color_attachments
            .iter()
            .map(|attachment| {
                // Look up image_view from registry
                let image_view = self.shared.dispatcher.device.resources.textures
                    .with(*attachment, |slot| slot.image_view)
                    .ok_or("Failed to find color attachment texture")?;

                Ok(vk::RenderingAttachmentInfo {
                    image_view,
                    image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
                    load_op: vk::AttachmentLoadOp::CLEAR,
                    store_op: vk::AttachmentStoreOp::STORE,
                    clear_value: vk::ClearValue {
                        color: vk::ClearColorValue {
                            float32: [0.0, 0.0, 0.0, 1.0],
                        },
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
            // Look up image_view from registry
            let image_view = self.shared.dispatcher.device.resources.textures
                .with(depth_stencil_attachment, |slot| slot.image_view)
                .ok_or("Failed to find depth attachment texture")?;

            Some(vk::RenderingAttachmentInfo {
                image_view,
                image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
                load_op: vk::AttachmentLoadOp::CLEAR,
                store_op: vk::AttachmentStoreOp::STORE,
                clear_value: vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 },
                },
                ..Default::default()
            })
        } else {
            None
        };

        if let Some(attachment_info) = attachment_info.as_ref() {
            if let Some(handle) = desc.depth_stencil_attachment {
                // Look up format from registry to determine if stencil is needed
                let format_opt = self.shared.dispatcher.device.resources.textures
                    .with(handle, |slot| {
                        let format: crate::types::ImageFormat = slot.format.into();
                        format
                    });

                if let Some(format) = format_opt {
                    rendering_info = rendering_info.depth_attachment(attachment_info);

                    // Only set stencil attachment if the format actually has stencil components
                    if format.has_stencil() {
                        rendering_info = rendering_info.stencil_attachment(attachment_info);
                    }
                } else {
                    // Fallback: assume depth-only format
                    rendering_info = rendering_info.depth_attachment(attachment_info);
                }
            }
        }

        unsafe {
            device.cmd_begin_rendering(self.shared.dispatch_span.command_buffer, &rendering_info);
            device.cmd_set_viewport(self.shared.dispatch_span.command_buffer, 0, &[viewport]);
            device.cmd_set_scissor(self.shared.dispatch_span.command_buffer, 0, &[scissor]);
        }

        Ok(VulkanPassRenderer {
            span: self.shared.clone(),
        })
    }

    fn end_rendering(
        &self,
        _renderer: <Self::A as Api>::PassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.shared
                .dispatcher
                .device
                .device
                .cmd_end_rendering(self.shared.dispatch_span.command_buffer);
        }

        Ok(())
    }

    fn submit(self) -> Result<(), Box<dyn Error>> {
        if let Some(swap) = self.shared.swapchain_opt.as_ref() {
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

            let barriers = [image_memory_barrier];
            let dependency_info = vk::DependencyInfo::default().image_memory_barriers(&barriers);

            unsafe {
                self.shared
                    .dispatcher
                    .device
                    .device
                    .cmd_pipeline_barrier2(self.shared.dispatch_span.command_buffer, &dependency_info);
            }
        }

        let render_finished: vk::Semaphore = self.shared.dispatch_span.sync_objects.render_finished.into();

        // AIDEV-NOTE: Only wait for image_acquired semaphore when there's a swapchain (fixes VUID-vkQueueSubmit-pWaitSemaphores-03238)
        // The semaphore is only signaled by acquire_next_image when swapchain is present
        let (wait_semaphores, wait_mask) = if self.shared.swapchain_opt.is_some() {
            let image_acquired: vk::Semaphore = self.shared.dispatch_span.sync_objects.image_acquired.into();
            (
                vec![image_acquired],
                vec![vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT],
            )
        } else {
            (vec![], vec![])
        };

        // AIDEV-NOTE: Only signal render_finished semaphore when there's a swapchain (fixes VUID-vkQueueSubmit-pSignalSemaphores-00067)
        // Non-swapchain frames (like texture upload) don't need to signal rendering completion for presentation
        let signal_semaphores = if self.shared.swapchain_opt.is_some() {
            vec![render_finished]
        } else {
            vec![]
        };

        unsafe {
            self.shared
                .dispatcher
                .device
                .device
                .end_command_buffer(self.shared.dispatch_span.command_buffer)?;
            let command_buffers = [self.shared.dispatch_span.command_buffer];
            let submit_info = vk::SubmitInfo::default()
                .wait_semaphores(&wait_semaphores)
                .wait_dst_stage_mask(&wait_mask)
                .command_buffers(&command_buffers)
                .signal_semaphores(&signal_semaphores);

            self.shared.dispatcher.device.device.queue_submit(
                self.shared.queue,
                &[submit_info],
                self.shared.dispatch_span.sync_objects.in_flight_fence,
            )?;
        }

        if let Some(swap) = self.shared.swapchain_opt.as_ref() {
            let wait_semaphors = [render_finished];
            let swapchains = [swap.swapchain.swapchain];
            let image_indices = [swap.swapchain_image.image_index];
            let present_info = vk::PresentInfoKHR::default()
                .wait_semaphores(&wait_semaphors) // &base.rendering_complete_semaphore)
                .swapchains(&swapchains)
                .image_indices(&image_indices);

            unsafe {
                swap.swapchain
                    .swapchain_loader
                    .queue_present(self.shared.queue, &present_info)
                    .unwrap();
            }

            swap.swapchain.push_image(swap.swapchain_image).unwrap();
        }

        // Return the span to the pool
        let mut spans = self.shared.dispatcher.spans.write().unwrap();
        spans.push_back(self.shared.dispatch_span);

        // Return the TempAllocator to the pool after resetting it
        let mut temp_allocator = self.shared.temp_allocator.write().unwrap();
        temp_allocator.reset();
        // We need to take ownership to return it to the pool, so we'll swap it with a dummy
        let allocator_to_return = std::mem::replace(
            &mut *temp_allocator,
            temp_allocator::TempAllocator::dummy(
                self.shared.dispatcher.device.clone(),
                self.shared.dispatcher.allocator.clone(),
            )
        );

        drop(temp_allocator); // Release the lock before acquiring the pool lock
        let mut pool = self.shared.dispatcher.temp_allocator_pool.write().unwrap();
        pool.push(allocator_to_return);

        Ok(())
    }

    fn swapchain_image(&self) -> types::Handle<types::Texture> {
        self.shared
            .swapchain_opt
            .as_ref()
            .map(|swap| swap.swapchain_image.image_handle)
            .unwrap()
    }

    fn insert_barriers(
        &self,
        barrier_descs: &[types::BarrierDesc],
    ) -> Result<(), Box<dyn Error>> {
        let mut memory_barriers = Vec::new();
        let mut buffer_barriers = Vec::new();
        let mut image_barriers = Vec::new();


        for barrier_desc in barrier_descs {
            match &barrier_desc.barrier_type {
                types::BarrierType::Global => {
                    let mut barrier = vk::MemoryBarrier2::default();
                    if let Some(dependency) = barrier_desc.src_dependency {
                        let dependency: VkBarrierDependency = dependency.into();
                        barrier = barrier
                            .src_stage_mask(dependency.stage_mask)
                            .src_access_mask(dependency.access_mask);
                    }

                    if let Some(dependency) = barrier_desc.dst_dependency {
                        let dependency: VkBarrierDependency = dependency.into();
                        barrier = barrier
                            .dst_stage_mask(dependency.stage_mask)
                            .dst_access_mask(dependency.access_mask);
                    }

                    memory_barriers.push(barrier);
                },
                types::BarrierType::Buffer(barrier_info) => {
                    let buffer = barrier_info.buffer;
                    let range = barrier_info.range;
                    let src_dispatcher = barrier_info.src_dispatcher;
                    let dst_dispatcher = barrier_info.dst_dispatcher;
                    // Look up buffer from registry
                    let vk_buffer = self.shared.dispatcher.device.resources.buffers
                        .with(buffer, |slot| slot.buffer)
                        .unwrap_or(vk::Buffer::null());
                    let mut barrier = vk::BufferMemoryBarrier2::default().buffer(vk_buffer);

                    if let Some(range) = range {
                        barrier = barrier.offset(range.first as u64).size(range.length as u64);
                    }

                    if let Some(family_idx) = src_dispatcher {
                        barrier = barrier.src_queue_family_index(family_idx);
                        if family_idx == self.shared.dispatcher.family_index {
                            if let Some(sem_handle) = barrier_desc.semaphore {
                                let semaphore: vk::Semaphore = sem_handle.into();
                                self.shared.signal_semaphores.write().unwrap().push(semaphore);
                            }
                        }
                    }

                    if let Some(family_idx) = dst_dispatcher {
                        barrier = barrier.dst_queue_family_index(family_idx);
                        if family_idx == self.shared.dispatcher.family_index {
                            if let Some(sem_handle) = barrier_desc.semaphore {
                                let semaphore: vk::Semaphore = sem_handle.into();
                                self.shared.wait_semaphores.write().unwrap().push(semaphore);
                            }
                        }
                    }

                    if let Some(dependency) = barrier_desc.src_dependency {
                        let dependency: VkBarrierDependency = dependency.into();
                        barrier = barrier
                            .src_stage_mask(dependency.stage_mask)
                            .src_access_mask(dependency.access_mask);
                    }

                    if let Some(dependency) = barrier_desc.dst_dependency {
                        let dependency: VkBarrierDependency = dependency.into();
                        barrier = barrier
                            .dst_stage_mask(dependency.stage_mask)
                            .dst_access_mask(dependency.access_mask);
                    }

                    buffer_barriers.push(barrier);
                },
                types::BarrierType::Image(barrier_info) => {
                    let texture = barrier_info.texture;
                    let subresource_range = barrier_info.subresource_range;
                    let src_dispatcher = barrier_info.src_dispatcher;
                    let dst_dispatcher = barrier_info.dst_dispatcher;
                    // Look up image from registry
                    let vk_image = self.shared.dispatcher.device.resources.textures
                        .with(texture, |slot| slot.image)
                        .unwrap_or(vk::Image::null());
                    let mut barrier = vk::ImageMemoryBarrier2::default()
                        .image(vk_image)
                        .subresource_range(subresource_range.into());

                    if let Some(family_idx) = src_dispatcher {
                        barrier = barrier.src_queue_family_index(family_idx);
                        if family_idx == self.shared.dispatcher.family_index {
                            if let Some(sem_handle) = barrier_desc.semaphore {
                                let semaphore: vk::Semaphore = sem_handle.into();
                                self.shared.signal_semaphores.write().unwrap().push(semaphore);
                            }
                        }
                    }

                    if let Some(family_idx) = dst_dispatcher {
                        barrier = barrier.dst_queue_family_index(family_idx);
                        if family_idx == self.shared.dispatcher.family_index {
                            if let Some(sem_handle) = barrier_desc.semaphore {
                                let semaphore: vk::Semaphore = sem_handle.into();
                                self.shared.wait_semaphores.write().unwrap().push(semaphore);
                            }
                        }
                    }

                    // AIDEV-NOTE: Image layout transitions require setting both old_layout and new_layout
                    // for Vulkan barriers to actually transition image layouts between usages.
                    // This fixes VUID-vkCmdDraw-None-09600 where images remain in wrong layout.
                    if let Some(dependency) = barrier_desc.src_dependency {
                        let dependency: VkBarrierDependency = dependency.into();
                        barrier = barrier
                            .src_stage_mask(dependency.stage_mask)
                            .src_access_mask(dependency.access_mask)
                            .old_layout(dependency.image_layout);
                    }

                    if let Some(dependency) = barrier_desc.dst_dependency {
                        let dependency: VkBarrierDependency = dependency.into();
                        barrier = barrier
                            .dst_stage_mask(dependency.stage_mask)
                            .dst_access_mask(dependency.access_mask)
                            .new_layout(dependency.image_layout);
                    }

                    image_barriers.push(barrier);
                },
            }
        }

        let dependency_info = vk::DependencyInfo::default()
            .memory_barriers(&memory_barriers)
            .buffer_memory_barriers(&buffer_barriers)
            .image_memory_barriers(&image_barriers);

        unsafe {
            self.shared
                .dispatcher
                .device
                .device
                .cmd_pipeline_barrier2(self.shared.dispatch_span.command_buffer, &dependency_info);
        }

        Ok(())
    }

    fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>> {
        // Look up Vulkan handles from registry
        let vk_image = self.shared.dispatcher.device.resources.textures
            .with(upload_desc.texture, |slot| slot.image)
            .ok_or("Failed to find texture for upload")?;
        let vk_buffer = self.shared.dispatcher.device.resources.buffers
            .with(upload_desc.buffer, |slot| slot.buffer)
            .ok_or("Failed to find buffer for upload")?;

        let mut aspect_mask = vk::ImageAspectFlags::empty();
        for region in upload_desc.regions.iter() {
            aspect_mask |= region.image_subresource.aspect_mask.into();
        }

        let min_mip_level = upload_desc
            .regions
            .iter()
            .map(|region| region.image_subresource.mip_level)
            .min()
            .unwrap();
        let max_mip_level = upload_desc
            .regions
            .iter()
            .map(|region| region.image_subresource.mip_level)
            .max()
            .unwrap();
        let min_layer = upload_desc
            .regions
            .iter()
            .map(|region| region.image_subresource.layer_range.first)
            .min()
            .unwrap();
        let max_layer = upload_desc
            .regions
            .iter()
            .map(|region| region.image_subresource.layer_range)
            .map(|range| range.first + range.length)
            .max()
            .unwrap();

        let barrier = vk::ImageMemoryBarrier2::default()
            .image(vk_image)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask,
                base_mip_level: min_mip_level,
                level_count: max_mip_level - min_mip_level + 1,
                base_array_layer: min_layer,
                layer_count: max_layer - min_layer,
            })
            .src_access_mask(vk::AccessFlags2::empty())
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .src_stage_mask(vk::PipelineStageFlags2::TOP_OF_PIPE)
            .dst_stage_mask(vk::PipelineStageFlags2::TRANSFER)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL);

        let barrier_arr = [barrier];
        let dependency_info = vk::DependencyInfo::default().image_memory_barriers(&barrier_arr);

        unsafe {
            self.shared
                .dispatcher
                .device
                .device
                .cmd_pipeline_barrier2(self.shared.dispatch_span.command_buffer, &dependency_info);
        }

        let copy_regions = upload_desc
            .regions
            .iter()
            .map(|region| {
                vk::BufferImageCopy2::default()
                    .buffer_offset(region.buffer_offset)
                    .buffer_row_length(region.buffer_row_length)
                    .buffer_image_height(region.buffer_image_height)
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: region.image_subresource.aspect_mask.into(),
                        mip_level: region.image_subresource.mip_level,
                        base_array_layer: region.image_subresource.layer_range.first,
                        layer_count: region.image_subresource.layer_range.length,
                    })
                    .image_extent(region.image_extent.into())
                    .image_offset(vk::Offset3D {
                        x: region.image_offset.width,
                        y: region.image_offset.height,
                        z: region.image_offset.depth,
                    })
            })
            .collect::<Vec<_>>();

        let copy_buffer_to_image_info = vk::CopyBufferToImageInfo2::default()
            .src_buffer(vk_buffer)
            .dst_image(vk_image)
            .dst_image_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .regions(&copy_regions);

        unsafe {
            self.shared
                .dispatcher
                .device
                .device
                .cmd_copy_buffer_to_image2(self.shared.dispatch_span.command_buffer, &copy_buffer_to_image_info);
        }

        Ok(())
    }

    fn dispatch_compute(
        &self,
        desc: types::ComputeDispatchDesc,
    ) -> Result<(), Box<dyn Error>> {
        let vk_pipeline: vk::Pipeline = desc.shader.into();

        unsafe {
            self.shared.dispatcher.device.device.cmd_bind_pipeline(
                self.shared.dispatch_span.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                vk_pipeline,
            );

            // Bind descriptor sets if any
            for (set_index, bind_group_handle) in desc.bind_groups.iter().enumerate() {
                let descriptor_set: vk::DescriptorSet = (*bind_group_handle).into();
                let pipeline_layout: vk::PipelineLayout = desc.shader.into();

                self.shared.dispatcher.device.device.cmd_bind_descriptor_sets(
                    self.shared.dispatch_span.command_buffer,
                    vk::PipelineBindPoint::COMPUTE,
                    pipeline_layout,
                    set_index as u32,
                    &[descriptor_set],
                    &[],
                );
            }

            self.shared.dispatcher.device.device.cmd_dispatch(
                self.shared.dispatch_span.command_buffer,
                desc.workgroups[0],
                desc.workgroups[1],
                desc.workgroups[2],
            );

            // AIDEV-NOTE: Add memory barrier after compute dispatch to ensure proper synchronization
            // This ensures compute writes are visible to subsequent operations
            let memory_barrier = vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE);

            let dependency_info = vk::DependencyInfo::default().memory_barriers(std::slice::from_ref(&memory_barrier));

            self.shared
                .dispatcher
                .device
                .device
                .cmd_pipeline_barrier2(self.shared.dispatch_span.command_buffer, &dependency_info);
        }

        Ok(())
    }

    fn allocate_temp_buffer(
        &mut self,
        size: u32,
    ) -> Result<temp_allocator::TempBuffer, Box<dyn Error>> {
        let mut temp_allocator = self.shared.temp_allocator.write().unwrap();
        temp_allocator.allocate(size)
    }
}
