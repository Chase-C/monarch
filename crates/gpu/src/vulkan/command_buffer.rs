use ash::vk;
use log::{trace, warn};
use smallvec::SmallVec;
use std::sync::Arc;

use crate::{Api, CommandBuffer, types};

use super::{
    VulkanApi, conversion,
    dispatcher::{CommandPoolEntry, DispatcherShared},
    pass_renderer::VulkanPassRenderer,
    swapchain::{SwapchainImage, SwapchainShared},
};

pub struct VulkanCommandBuffer {
    pub(crate) dispatcher: Arc<DispatcherShared>,
    pub(crate) frame_number: u64,
    pub(crate) frame_slot: usize,
    pub(crate) pool: Option<CommandPoolEntry>,
    pub(crate) signal_semaphores: SmallVec<[SemaphoreData; 2]>,
    pub(crate) wait_semaphores: SmallVec<[SemaphoreData; 2]>,
    pub(crate) swapchain_opt: Option<SwapchainData>,
    /// The dispatcher timeline value this recording promised to signal.
    /// Set at begin, cleared at submit. If the buffer is dropped while this
    /// is still set (begun but never submitted — a legitimate error-handling
    /// path), drop host-signals the value so deferred destruction and teardown
    /// waits keyed on the timeline are not stuck forever.
    pub(crate) pending_timeline: Option<(vk::Semaphore, u64)>,
    pub(crate) swapchain_bound: bool,
    pub(crate) timing_enabled: bool,
}

pub(crate) struct SemaphoreData {
    pub(crate) semaphore: vk::Semaphore,
    pub(crate) value: u64,
    pub(crate) stage_mask: vk::PipelineStageFlags2,
}

pub(crate) struct SwapchainData {
    pub(crate) swapchain: Arc<SwapchainShared>,
    pub(crate) swapchain_image: SwapchainImage,
}

fn color_attachment_info(
    image_view: vk::ImageView,
    attachment: &types::ColorTarget,
) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo {
        image_view,
        image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
        load_op: attachment.load_op.into(),
        store_op: attachment.store_op.into(),
        clear_value: vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [
                    attachment.clear_color.r,
                    attachment.clear_color.g,
                    attachment.clear_color.b,
                    attachment.clear_color.a,
                ],
            },
        },
        ..Default::default()
    }
}

fn depth_attachment_info(
    image_view: vk::ImageView,
    attachment: &types::DepthTarget,
) -> vk::RenderingAttachmentInfo<'static> {
    depth_stencil_attachment_info(image_view, attachment.load_op, attachment.store_op, attachment)
}

fn stencil_attachment_info(
    image_view: vk::ImageView,
    attachment: &types::DepthTarget,
) -> vk::RenderingAttachmentInfo<'static> {
    depth_stencil_attachment_info(
        image_view,
        attachment.stencil_load_op,
        attachment.stencil_store_op,
        attachment,
    )
}

fn depth_stencil_attachment_info(
    image_view: vk::ImageView,
    load_op: types::LoadOp,
    store_op: types::StoreOp,
    attachment: &types::DepthTarget,
) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo {
        image_view,
        image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
        load_op: load_op.into(),
        store_op: store_op.into(),
        clear_value: vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue {
                depth: attachment.clear_depth,
                stencil: attachment.clear_stencil,
            },
        },
        ..Default::default()
    }
}

impl VulkanCommandBuffer {
    pub(crate) fn command_buffer(&self) -> vk::CommandBuffer {
        self.pool
            .as_ref()
            .expect("command pool present while command buffer is live")
            .command_buffer
    }

    pub(crate) fn return_pool(&mut self) {
        if let Some(pool) = self.pool.take() {
            self.dispatcher.return_pool(self.frame_slot, pool);
        }
    }

    pub(crate) fn release_swapchain_claim(&mut self) {
        if self.swapchain_bound {
            self.dispatcher.frame_slots[self.frame_slot]
                .swapchain_bound
                .store(false, std::sync::atomic::Ordering::Release);
            self.swapchain_bound = false;
        }
    }
}

impl CommandBuffer for VulkanCommandBuffer {
    type A = VulkanApi;
    type PassRenderer<'a>
        = VulkanPassRenderer<'a>
    where
        Self: 'a;

    fn begin_gpu_timing(&mut self) -> Result<(), types::RecordError> {
        assert!(!self.timing_enabled, "GPU timing may only begin once per recording");
        if self.dispatcher.timestamp_valid_bits == 0 {
            return Err(types::RecordError::TimestampsUnsupported);
        }
        let device = &self.dispatcher.device.handles.device;
        let pool = self.pool.as_mut().expect("live command pool");
        let queries = match pool.timestamps {
            Some(queries) => queries,
            None => {
                let queries = unsafe {
                    device.create_query_pool(
                        &vk::QueryPoolCreateInfo::default()
                            .query_type(vk::QueryType::TIMESTAMP)
                            .query_count(2),
                        None,
                    )?
                };
                pool.timestamps = Some(queries);
                queries
            },
        };
        unsafe {
            device.cmd_reset_query_pool(pool.command_buffer, queries, 0, 2);
            device.cmd_write_timestamp2(pool.command_buffer, vk::PipelineStageFlags2::ALL_COMMANDS, queries, 0);
        }
        self.timing_enabled = true;
        Ok(())
    }

    fn begin_rendering(
        &mut self,
        desc: types::PassRendererDesc,
    ) -> Result<Self::PassRenderer<'_>, types::RecordError> {
        let device = &self.dispatcher.device.handles.device;
        let resources = self
            .dispatcher
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");

        let bounds = desc
            .draw_area
            .bounds
            .map(|bounds| bounds.into())
            .or(self.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or(types::RecordError::MissingBounds)?;

        let viewport = desc
            .draw_area
            .viewport
            .map(|viewport| viewport.into())
            .or(self.swapchain_opt.as_ref().map(|swap| vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: swap.swapchain_image.image_extent.width as f32,
                height: swap.swapchain_image.image_extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }))
            .ok_or(types::RecordError::MissingViewport)?;

        let scissor = desc
            .draw_area
            .scissor
            .map(|scissor| scissor.into())
            .or(self.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or(types::RecordError::MissingScissor)?;

        let color_attachments = desc
            .color_attachments
            .iter()
            .map(|attachment| {
                let image_metadata = resources
                    .textures
                    .get(attachment.texture.data())
                    .and_then(Option::as_ref)
                    .ok_or(types::RecordError::InvalidHandle {
                        kind: types::ResourceKind::Texture,
                    })?;

                Ok(color_attachment_info(image_metadata.image_view, attachment))
            })
            .collect::<Result<SmallVec<[_; 4]>, types::RecordError>>()?;

        let mut rendering_info = vk::RenderingInfo::default()
            .color_attachments(&color_attachments)
            .layer_count(1)
            .render_area(bounds);

        let depth_stencil_attachment = if let Some(depth_stencil_attachment) = desc.depth_stencil_attachment.as_ref() {
            let image_metadata = resources
                .textures
                .get(depth_stencil_attachment.texture.data())
                .and_then(Option::as_ref)
                .ok_or(types::RecordError::InvalidHandle {
                    kind: types::ResourceKind::Texture,
                })?;

            Some((
                image_metadata.format,
                depth_attachment_info(image_metadata.image_view, depth_stencil_attachment),
                stencil_attachment_info(image_metadata.image_view, depth_stencil_attachment),
            ))
        } else {
            None
        };

        if let Some((format, depth_attachment_info, stencil_attachment_info)) = depth_stencil_attachment.as_ref() {
            let format: crate::types::ImageFormat = (*format).into();
            rendering_info = rendering_info.depth_attachment(depth_attachment_info);
            if format.has_stencil() {
                rendering_info = rendering_info.stencil_attachment(stencil_attachment_info);
            }
        }

        unsafe {
            device.cmd_begin_rendering(self.command_buffer(), &rendering_info);
            device.cmd_set_viewport(self.command_buffer(), 0, &[viewport]);
            device.cmd_set_scissor(self.command_buffer(), 0, &[scissor]);
        }

        let default_index_buffer = *self
            .dispatcher
            .device
            .default_index_buffer
            .get()
            .expect("default index buffer initialized");

        Ok(VulkanPassRenderer {
            context: &self.dispatcher.device,
            resources,
            command_buffer: self.command_buffer(),
            default_index_buffer,
        })
    }

    fn bind_swapchain(
        &mut self,
        swapchain: &<Self::A as Api>::Swapchain,
    ) -> Result<types::Handle<types::Texture>, types::SwapchainError> {
        if self.dispatcher.frame_slots[self.frame_slot]
            .swapchain_bound
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            )
            .is_err()
        {
            return Err(types::SwapchainError::AlreadyBound);
        }
        self.swapchain_bound = true;

        let image_acquired = self.dispatcher.frame_slots[self.frame_slot].image_acquired;
        let swapchain_image = match swapchain.shared.acquire_image(&image_acquired) {
            Ok(image) => image,
            Err(err) => {
                self.release_swapchain_claim();
                return Err(err);
            },
        };
        let image_memory_barrier = vk::ImageMemoryBarrier2::default()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .src_access_mask(vk::AccessFlags2::NONE)
            .src_stage_mask(vk::PipelineStageFlags2::NONE)
            .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .image(swapchain_image.image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            });

        let barriers = [image_memory_barrier];
        let dependency_info = vk::DependencyInfo::default().image_memory_barriers(&barriers);

        unsafe {
            self.dispatcher
                .device
                .handles
                .device
                .cmd_pipeline_barrier2(self.command_buffer(), &dependency_info);
        }

        let image = swapchain_image.image_handle;
        self.swapchain_opt = Some(SwapchainData {
            swapchain: swapchain.shared.clone(),
            swapchain_image,
        });

        self.wait_semaphores.push(SemaphoreData {
            semaphore: image_acquired,
            value: 0,
            stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        });

        let image_rendered = self
            .swapchain_opt
            .as_ref()
            .expect("swapchain just bound")
            .swapchain_image
            .image_rendered;
        self.signal_semaphores.push(SemaphoreData {
            semaphore: image_rendered,
            value: 0,
            // Present must wait until every submitted command that touched the
            // swapchain image is complete, including compute or transfer work.
            stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
        });

        Ok(image)
    }

    fn insert_barriers(
        &mut self,
        barrier_descs: &[types::BarrierDesc],
    ) -> Result<(), types::RecordError> {
        let mut memory_barriers = SmallVec::<[vk::MemoryBarrier2; 4]>::new();
        let mut buffer_barriers = SmallVec::<[vk::BufferMemoryBarrier2; 4]>::new();
        let mut image_barriers = SmallVec::<[vk::ImageMemoryBarrier2; 4]>::new();
        let resources = self
            .dispatcher
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");

        for barrier_desc in barrier_descs {
            match &barrier_desc.barrier_type {
                types::BarrierType::Global { src_access, dst_access } => {
                    let barrier = vk::MemoryBarrier2::default()
                        .src_stage_mask(barrier_desc.src_stage.into())
                        .dst_stage_mask(barrier_desc.dst_stage.into())
                        .src_access_mask(conversion::build_src_access_flags(barrier_desc.src_stage, *src_access))
                        .dst_access_mask(conversion::build_dst_access_flags(barrier_desc.dst_stage, *dst_access));

                    memory_barriers.push(barrier);
                },
                types::BarrierType::Buffer {
                    buffer,
                    src_access,
                    dst_access,
                    queue_transfer,
                } => {
                    let buffer_metadata = resources.buffers.get(buffer.data()).and_then(Option::as_ref).ok_or(
                        types::RecordError::InvalidHandle {
                            kind: types::ResourceKind::Buffer,
                        },
                    )?;

                    let mut barrier = vk::BufferMemoryBarrier2::default()
                        .buffer(buffer_metadata.buffer)
                        .src_stage_mask(barrier_desc.src_stage.into())
                        .dst_stage_mask(barrier_desc.dst_stage.into())
                        .src_access_mask(conversion::build_src_access_flags(barrier_desc.src_stage, *src_access))
                        .dst_access_mask(conversion::build_dst_access_flags(barrier_desc.dst_stage, *dst_access))
                        .offset(0)
                        .size(vk::WHOLE_SIZE);

                    if let Some(queue_transfer) = queue_transfer {
                        let semaphore_metadata = resources
                            .semaphores
                            .get(queue_transfer.semaphore.data())
                            .and_then(Option::as_ref)
                            .ok_or(types::RecordError::InvalidHandle {
                                kind: types::ResourceKind::Semaphore,
                            })?;

                        let semaphore_data = SemaphoreData {
                            semaphore: semaphore_metadata.semaphore,
                            value: self.frame_number,
                            stage_mask: barrier_desc.src_stage.into(),
                        };

                        if queue_transfer.src_queue == self.dispatcher.family_index {
                            self.signal_semaphores.push(semaphore_data);
                        } else if queue_transfer.dst_queue == self.dispatcher.family_index {
                            self.wait_semaphores.push(semaphore_data);
                        } else {
                            return Err(types::RecordError::QueueFamilyMismatch {
                                src: queue_transfer.src_queue,
                                dst: queue_transfer.dst_queue,
                                current: self.dispatcher.family_index,
                            });
                        }

                        barrier = barrier
                            .src_queue_family_index(queue_transfer.src_queue)
                            .dst_queue_family_index(queue_transfer.dst_queue);
                    }

                    buffer_barriers.push(barrier);
                },
                types::BarrierType::Image {
                    texture,
                    old_layout,
                    new_layout,
                    queue_transfer,
                } => {
                    let image_metadata = resources.textures.get(texture.data()).and_then(Option::as_ref).ok_or(
                        types::RecordError::InvalidHandle {
                            kind: types::ResourceKind::Texture,
                        },
                    )?;

                    let (src_access_mask, old_layout) = conversion::build_src_image_access_and_layout(*old_layout);
                    let (dst_access_mask, new_layout) = conversion::build_dst_image_access_and_layout(*new_layout);

                    let mut barrier = vk::ImageMemoryBarrier2::default()
                        .image(image_metadata.image)
                        .src_stage_mask(barrier_desc.src_stage.into())
                        .dst_stage_mask(barrier_desc.dst_stage.into())
                        .src_access_mask(src_access_mask)
                        .dst_access_mask(dst_access_mask)
                        .old_layout(old_layout)
                        .new_layout(new_layout)
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: image_metadata.aspect_mask,
                            base_mip_level: 0,
                            level_count: vk::REMAINING_MIP_LEVELS,
                            base_array_layer: 0,
                            layer_count: vk::REMAINING_ARRAY_LAYERS,
                        });

                    if let Some(queue_transfer) = queue_transfer {
                        let semaphore_metadata = resources
                            .semaphores
                            .get(queue_transfer.semaphore.data())
                            .and_then(Option::as_ref)
                            .ok_or(types::RecordError::InvalidHandle {
                                kind: types::ResourceKind::Semaphore,
                            })?;

                        let semaphore_data = SemaphoreData {
                            semaphore: semaphore_metadata.semaphore,
                            value: self.frame_number,
                            stage_mask: barrier_desc.src_stage.into(),
                        };

                        if queue_transfer.src_queue == self.dispatcher.family_index {
                            self.signal_semaphores.push(semaphore_data);
                        } else if queue_transfer.dst_queue == self.dispatcher.family_index {
                            self.wait_semaphores.push(semaphore_data);
                        } else {
                            return Err(types::RecordError::QueueFamilyMismatch {
                                src: queue_transfer.src_queue,
                                dst: queue_transfer.dst_queue,
                                current: self.dispatcher.family_index,
                            });
                        }

                        barrier = barrier
                            .src_queue_family_index(queue_transfer.src_queue)
                            .dst_queue_family_index(queue_transfer.dst_queue);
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
            self.dispatcher
                .device
                .handles
                .device
                .cmd_pipeline_barrier2(self.command_buffer(), &dependency_info);
        }

        Ok(())
    }

    fn copy_buffer(
        &mut self,
        copy_desc: &types::BufferCopyDesc,
    ) -> Result<(), types::RecordError> {
        let regions = copy_desc
            .regions
            .iter()
            .map(|region| {
                vk::BufferCopy2::default()
                    .src_offset(region.src_offset)
                    .dst_offset(region.dst_offset)
                    .size(region.size)
            })
            .collect::<SmallVec<[_; 8]>>();

        let resources = &self
            .dispatcher
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");

        let src_metadata = resources
            .buffers
            .get(copy_desc.src_buffer.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            })?;

        let dst_metadata = resources
            .buffers
            .get(copy_desc.dst_buffer.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            })?;

        let copy_info = vk::CopyBufferInfo2::default()
            .src_buffer(src_metadata.buffer)
            .dst_buffer(dst_metadata.buffer)
            .regions(&regions);

        unsafe {
            self.dispatcher
                .device
                .handles
                .device
                .cmd_copy_buffer2(self.command_buffer(), &copy_info);
        }

        Ok(())
    }

    fn copy_texture(
        &mut self,
        upload_desc: &types::TextureCopyDesc,
    ) -> Result<(), types::RecordError> {
        let resources = &self
            .dispatcher
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");

        let image_metadata = resources
            .textures
            .get(upload_desc.texture.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Texture,
            })?;

        let buffer_metadata = resources
            .buffers
            .get(upload_desc.buffer.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            })?;

        assert!(
            !upload_desc.regions.is_empty(),
            "TextureCopyDesc::regions must contain at least one region"
        );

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
            .collect::<SmallVec<[_; 8]>>();

        match upload_desc.direction {
            types::TextureCopyDirection::BufferToTexture => {
                let copy_info = vk::CopyBufferToImageInfo2::default()
                    .src_buffer(buffer_metadata.buffer)
                    .dst_image(image_metadata.image)
                    .dst_image_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .regions(&copy_regions);

                unsafe {
                    self.dispatcher
                        .device
                        .handles
                        .device
                        .cmd_copy_buffer_to_image2(self.command_buffer(), &copy_info);
                }
            },
            types::TextureCopyDirection::TextureToBuffer => {
                let copy_info = vk::CopyImageToBufferInfo2::default()
                    .src_image(image_metadata.image)
                    .src_image_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                    .dst_buffer(buffer_metadata.buffer)
                    .regions(&copy_regions);

                unsafe {
                    self.dispatcher
                        .device
                        .handles
                        .device
                        .cmd_copy_image_to_buffer2(self.command_buffer(), &copy_info);
                }
            },
        }

        Ok(())
    }

    fn dispatch_compute(
        &mut self,
        dispatch_desc: types::ComputeDispatchDesc,
    ) -> Result<(), types::RecordError> {
        let device = &self.dispatcher.device.handles.device;
        let resources = &self
            .dispatcher
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");

        let shader_metadata = resources
            .shaders
            .get(dispatch_desc.shader.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            })?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer(),
                vk::PipelineBindPoint::COMPUTE,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = dispatch_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer(),
                    self.dispatcher.device.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            device.cmd_dispatch(
                self.command_buffer(),
                dispatch_desc.workgroups[0],
                dispatch_desc.workgroups[1],
                dispatch_desc.workgroups[2],
            );
        }

        Ok(())
    }

    fn dispatch_compute_indirect(
        &mut self,
        dispatch_desc: types::ComputeIndirectDispatchDesc,
    ) -> Result<(), types::RecordError> {
        let device = &self.dispatcher.device.handles.device;
        let resources = &self
            .dispatcher
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");

        let shader_metadata = resources
            .shaders
            .get(dispatch_desc.shader.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            })?;

        let buffer_metadata = resources
            .buffers
            .get(dispatch_desc.indirect_buffer.data())
            .and_then(Option::as_ref)
            .ok_or(types::RecordError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            })?;

        unsafe {
            device.cmd_bind_pipeline(
                self.command_buffer(),
                vk::PipelineBindPoint::COMPUTE,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = dispatch_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.command_buffer(),
                    self.dispatcher.device.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            device.cmd_dispatch_indirect(
                self.command_buffer(),
                buffer_metadata.buffer,
                dispatch_desc.indirect_offset,
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_attachment_info_uses_target_ops_and_clear_color() {
        let target = types::ColorTarget {
            load_op: types::LoadOp::Load,
            store_op: types::StoreOp::DontCare,
            clear_color: types::Rgba {
                r: 0.1,
                g: 0.2,
                b: 0.3,
                a: 0.4,
            },
            ..Default::default()
        };

        let info = color_attachment_info(vk::ImageView::null(), &target);

        assert_eq!(info.load_op, vk::AttachmentLoadOp::LOAD);
        assert_eq!(info.store_op, vk::AttachmentStoreOp::DONT_CARE);
        unsafe {
            assert_eq!(info.clear_value.color.float32, [0.1, 0.2, 0.3, 0.4]);
        }
    }

    #[test]
    fn depth_and_stencil_attachment_infos_use_their_own_ops_and_clear_values() {
        let target = types::DepthTarget {
            load_op: types::LoadOp::Clear,
            store_op: types::StoreOp::Store,
            stencil_load_op: types::LoadOp::Load,
            stencil_store_op: types::StoreOp::DontCare,
            clear_depth: 0.25,
            clear_stencil: 13,
            ..Default::default()
        };

        let depth = depth_attachment_info(vk::ImageView::null(), &target);
        let stencil = stencil_attachment_info(vk::ImageView::null(), &target);

        assert_eq!(depth.load_op, vk::AttachmentLoadOp::CLEAR);
        assert_eq!(depth.store_op, vk::AttachmentStoreOp::STORE);
        assert_eq!(stencil.load_op, vk::AttachmentLoadOp::LOAD);
        assert_eq!(stencil.store_op, vk::AttachmentStoreOp::DONT_CARE);
        unsafe {
            assert_eq!(depth.clear_value.depth_stencil.depth, 0.25);
            assert_eq!(stencil.clear_value.depth_stencil.stencil, 13);
        }
    }

    /// GPU-gated: requires a Vulkan device. Run with
    /// `cargo test -p monarch-gpu texture_copy_round_trips_pixels_to_readback_buffer -- --ignored`.
    #[test]
    #[ignore = "requires a Vulkan device"]
    fn texture_copy_round_trips_pixels_to_readback_buffer() {
        use crate::types::{
            BarrierDesc, BarrierType, BufferDesc, BufferScheme, BufferUsage, DeviceCreateDesc, DispatchCapabilities,
            DispatcherDesc, Extent3D, ImageLayout, ImageUsage, InstanceCreateDesc, MemoryLocation, PipelineStage,
            TextureCopyDesc, TextureCopyDirection, TextureCopyRegion, TextureDesc, TextureDimension,
        };
        use crate::{Api, Dispatcher, Instance, ResourceManager};

        let instance = VulkanApi::initialize(InstanceCreateDesc {
            application_name: "texture_copy_round_trip_test",
            application_version: 1,
            enable_validation: true,
            ..Default::default()
        })
        .expect("initialize Vulkan");
        let devices = instance.enumerate_devices(None).expect("enumerate devices");
        let selected = devices.first().expect("no Vulkan device");
        let mut device_resources = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Transfer,
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                ..Default::default()
            })
            .expect("create device");
        let dispatcher = device_resources.dispatchers[0].clone();
        let rm = &mut device_resources.resource_manager;

        let pixels: [u8; 16] = [
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0x00,
        ];
        let staging = rm
            .create_buffer(&BufferDesc {
                debug_name: Some("round_trip_staging"),
                size: pixels.len(),
                usage: BufferUsage::TransferSrc,
                location: MemoryLocation::CpuToGpu,
                scheme: BufferScheme::Managed,
            })
            .expect("create staging buffer");
        let readback = rm
            .create_buffer(&BufferDesc {
                debug_name: Some("round_trip_readback"),
                size: pixels.len(),
                usage: BufferUsage::TransferDst,
                location: MemoryLocation::GpuToCpu,
                scheme: BufferScheme::Managed,
            })
            .expect("create readback buffer");
        let texture = rm
            .create_texture(&TextureDesc {
                debug_name: Some("round_trip_texture"),
                dimension: TextureDimension::D2,
                dimensions: [2, 2, 1],
                mip_levels: 1,
                format: types::ImageFormat::R8G8B8A8Unorm,
                usage: ImageUsage::TransferSrc | ImageUsage::TransferDst,
            })
            .expect("create texture");

        rm.copy_slice_to_buffer(types::SliceToBufferCopyDesc {
            slice: &pixels,
            buffer: staging,
            offset: 0,
        })
        .expect("write staging buffer");

        let regions = [TextureCopyRegion {
            image_extent: Extent3D {
                width: 2,
                height: 2,
                depth: 1,
            },
            ..Default::default()
        }];
        let mut cmd = dispatcher.begin_command_buffer().expect("begin command buffer");
        cmd.insert_barriers(&[BarrierDesc {
            barrier_type: BarrierType::Image {
                texture,
                old_layout: ImageLayout::Undefined,
                new_layout: ImageLayout::TransferDst,
                queue_transfer: None,
            },
            src_stage: PipelineStage::empty(),
            dst_stage: PipelineStage::Transfer,
        }])
        .expect("transition texture to transfer dst");
        cmd.copy_texture(&TextureCopyDesc {
            direction: TextureCopyDirection::BufferToTexture,
            texture,
            buffer: staging,
            regions: &regions,
        })
        .expect("upload texture");
        cmd.insert_barriers(&[BarrierDesc {
            barrier_type: BarrierType::Image {
                texture,
                old_layout: ImageLayout::TransferDst,
                new_layout: ImageLayout::TransferSrc,
                queue_transfer: None,
            },
            src_stage: PipelineStage::Transfer,
            dst_stage: PipelineStage::Transfer,
        }])
        .expect("transition texture to transfer src");
        cmd.copy_texture(&TextureCopyDesc {
            direction: TextureCopyDirection::TextureToBuffer,
            texture,
            buffer: readback,
            regions: &regions,
        })
        .expect("read back texture");
        dispatcher.submit_command_buffer(cmd).expect("submit copy commands");

        // Test shortcut: wait for the transfer to finish before reading the
        // mapped coherent readback buffer. Production readback code should use
        // its normal GPU completion primitive, and add a buffer barrier if more
        // GPU work depends on the transfer write before host reads it.
        unsafe {
            dispatcher
                .shared
                .device
                .handles
                .device
                .queue_wait_idle(dispatcher.shared.queue)
                .expect("wait for copy completion");
        }

        let resources = dispatcher
            .shared
            .device
            .resources
            .read()
            .expect("resource registry lock poisoned");
        let readback_metadata = resources
            .buffers
            .get(readback.data())
            .and_then(Option::as_ref)
            .expect("readback buffer metadata");
        let slab = readback_metadata
            .allocation
            .mapped_slab()
            .expect("readback buffer is mapped");
        let bytes = unsafe { std::slice::from_raw_parts(slab.ptr.cast_const(), pixels.len()) };
        assert_eq!(bytes, pixels);
    }
}

impl Drop for VulkanCommandBuffer {
    fn drop(&mut self) {
        trace!("Dropping Vulkan command buffer wrapper");

        if let Some(swap) = self.swapchain_opt.take() {
            self.dispatcher.present_abandoned_swapchain(self.frame_slot, swap);
        }
        self.release_swapchain_claim();

        if let Some((semaphore, value)) = self.pending_timeline.take() {
            warn!(
                "Command buffer dropped without submit, host-signaling timeline frame {}",
                value
            );
            let already_signaled = unsafe {
                self.dispatcher
                    .device
                    .handles
                    .device
                    .get_semaphore_counter_value(semaphore)
                    .is_ok_and(|counter| counter >= value)
            };
            let signaled = if already_signaled {
                true
            } else {
                let signal_info = vk::SemaphoreSignalInfo::default().semaphore(semaphore).value(value);
                match unsafe { self.dispatcher.device.handles.device.signal_semaphore(&signal_info) } {
                    Ok(()) => true,
                    Err(e) => {
                        warn!("Failed to host-signal abandoned timeline value: {:?}", e);
                        false
                    },
                }
            };
            if signaled {
                self.dispatcher
                    .last_submitted_frame
                    .fetch_max(value, std::sync::atomic::Ordering::Release);
                self.dispatcher
                    .frame_number
                    .fetch_max(value + 1, std::sync::atomic::Ordering::Relaxed);
            }
        }

        self.return_pool();
    }
}
