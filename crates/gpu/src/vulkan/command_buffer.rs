use ash::vk;
use log::debug;
use std::{
    error::Error,
    sync::{Arc, RwLock},
};

use crate::{Api, CommandBuffer, temp_allocator, types, vulkan::instance::DeviceShared};

use super::{
    VulkanApi, conversion,
    pass_renderer::VulkanPassRenderer,
    swapchain::{SwapchainImage, SwapchainShared},
};

pub struct VulkanCommandBuffer {
    pub(crate) shared: Arc<CommandBufferShared>,
}

pub(crate) struct CommandBufferShared {
    pub(crate) device: Arc<DeviceShared>,
    pub(crate) buffer_index: usize,
    pub(crate) family_index: u32,
    pub(crate) command_pool: vk::CommandPool,
    pub(crate) command_buffer: vk::CommandBuffer,
    #[allow(dead_code)]
    pub(crate) temp_allocator: RwLock<temp_allocator::TempAllocator>,
    pub(crate) default_index_buffer: types::Handle<types::Buffer>,
    pub(crate) image_acquired: vk::Semaphore,
    pub(crate) mutable_state: RwLock<CommandBufferMutable>,
}

pub(crate) struct CommandBufferMutable {
    pub(crate) frame_number: u64,
    pub(crate) signal_semaphores: Vec<SemaphoreData>,
    pub(crate) wait_semaphores: Vec<SemaphoreData>,
    pub(crate) swapchain_opt: Option<SwapchainData>,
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

impl CommandBuffer for VulkanCommandBuffer {
    type A = VulkanApi;
    type PassRenderer<'a>
        = VulkanPassRenderer<'a>
    where
        Self: 'a;

    fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<Self::PassRenderer<'_>, Box<dyn Error>> {
        let device = &self.shared.device.handles.device;
        let mutable_state = self
            .shared
            .mutable_state
            .read()
            .map_err(|_| "Failed to lock command buffer mutable state")?;

        let resources = self
            .shared
            .device
            .resources
            .read()
            .map_err(|_| "Failed to lock device resources")?;

        let bounds = desc
            .draw_area
            .bounds
            .map(|bounds| bounds.into())
            .or(mutable_state.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or("No given bounds")?;

        let viewport = desc
            .draw_area
            .viewport
            .map(|viewport| viewport.into())
            .or(mutable_state.swapchain_opt.as_ref().map(|swap| vk::Viewport {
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
            .or(mutable_state.swapchain_opt.as_ref().map(|swap| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: swap.swapchain_image.image_extent,
            }))
            .ok_or("No given scissor")?;

        let color_attachments = desc
            .color_attachments
            .iter()
            .map(|attachment| {
                // Look up image_view from registry
                let image_metadata = resources
                    .textures
                    .get(attachment.data())
                    .ok_or("Failed to find color attachment texture")?;

                Ok(vk::RenderingAttachmentInfo {
                    image_view: image_metadata.image_view,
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
            let image_metadata = resources
                .textures
                .get(depth_stencil_attachment.data())
                .ok_or("Failed to find depth attachment texture")?;

            Some(vk::RenderingAttachmentInfo {
                image_view: image_metadata.image_view,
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
                let image_metadata = resources
                    .textures
                    .get(handle.data())
                    .ok_or("Failed to find depth attachment texture")?;

                let format: crate::types::ImageFormat = image_metadata.format.into();
                rendering_info = rendering_info.depth_attachment(attachment_info);
                // Only set stencil attachment if the format actually has stencil components
                if format.has_stencil() {
                    rendering_info = rendering_info.stencil_attachment(attachment_info);
                }
            }
        }

        unsafe {
            device.cmd_begin_rendering(self.shared.command_buffer, &rendering_info);
            device.cmd_set_viewport(self.shared.command_buffer, 0, &[viewport]);
            device.cmd_set_scissor(self.shared.command_buffer, 0, &[scissor]);
        }

        Ok(VulkanPassRenderer {
            context: &self.shared.device,
            command_buffer: self.shared.command_buffer,
            default_index_buffer: self.shared.default_index_buffer,
        })
    }

    fn end_rendering(
        &self,
        _renderer: Self::PassRenderer<'_>,
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.shared
                .device
                .handles
                .device
                .cmd_end_rendering(self.shared.command_buffer);
        }

        Ok(())
    }

    fn bind_swapchain(
        &mut self,
        swapchain: &<Self::A as Api>::Swapchain,
    ) -> Result<types::Handle<types::Texture>, Box<dyn Error>> {
        let swapchain_image = swapchain.shared.acquire_image(&self.shared.image_acquired)?;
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
            self.shared
                .device
                .handles
                .device
                .cmd_pipeline_barrier2(self.shared.command_buffer, &dependency_info);
        }

        let image = swapchain_image.image_handle.clone();
        let mut mutable_state = self
            .shared
            .mutable_state
            .write()
            .map_err(|_| "Failed to lock command buffer mutable state")?;

        mutable_state.swapchain_opt = Some(SwapchainData {
            swapchain: swapchain.shared.clone(),
            swapchain_image,
        });

        mutable_state.wait_semaphores.push(SemaphoreData {
            semaphore: self.shared.image_acquired,
            value: 0,
            stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        });

        mutable_state.signal_semaphores.push(SemaphoreData {
            semaphore: swapchain_image.image_rendered,
            value: 0,
            stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        });

        Ok(image)
    }

    /*
    fn insert_barriers(
        &self,
        barrier_descs: &[types::BarrierDesc],
    ) -> Result<(), Box<dyn Error>> {
        let barriers = barrier_descs.iter().map(|barrier_desc| {
            let src_stage: vk::PipelineStageFlags2 = barrier_desc.src_stage.into();
            let dst_stage: vk::PipelineStageFlags2 = barrier_desc.dst_stage.into();

            let src_access_mask = {
                let mut access_mask = vk::AccessFlags2::empty();

                if barrier_desc.src_stage.contains(types::BarrierStage::Transfer) {
                    access_mask |= vk::AccessFlags2::TRANSFER_WRITE;
                }

                if barrier_desc.src_stage.contains(types::BarrierStage::ComputeShader)
                    || barrier_desc.src_stage.contains(types::BarrierStage::VertexShader)
                    || barrier_desc.src_stage.contains(types::BarrierStage::FragmentShader)
                    || barrier_desc.src_stage.contains(types::BarrierStage::MeshShader)
                    || barrier_desc.src_stage.contains(types::BarrierStage::TaskShader)
                    || barrier_desc.src_stage.contains(types::BarrierStage::RayTracing)
                {
                    access_mask |= vk::AccessFlags2::SHADER_WRITE;
                }

                if barrier_desc.src_stage.contains(types::BarrierStage::ColorOut) {
                    access_mask |= vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
                }

                if barrier_desc.src_stage.contains(types::BarrierStage::FragmentTests) {
                    access_mask |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE;
                }

                if barrier_desc.src_stage.contains(types::BarrierStage::Host) {
                    access_mask |= vk::AccessFlags2::HOST_WRITE;
                }

                if barrier_desc.src_stage.contains(types::BarrierStage::AllCommands)
                    || barrier_desc.src_stage.contains(types::BarrierStage::PreRaster)
                    || barrier_desc.src_stage.contains(types::BarrierStage::AllGraphics)
                {
                    access_mask |= vk::AccessFlags2::MEMORY_WRITE;
                }

                access_mask
            };

            let dst_access_mask = {
                let mut access_mask = vk::AccessFlags2::empty();

                if barrier_desc.dst_stage.contains(types::BarrierStage::Transfer) {
                    access_mask |= vk::AccessFlags2::TRANSFER_READ;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::ComputeShader)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::VertexShader)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::FragmentShader)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::MeshShader)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::TaskShader)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::RayTracing)
                {
                    access_mask |= vk::AccessFlags2::SHADER_READ
                        | vk::AccessFlags2::UNIFORM_READ
                        | vk::AccessFlags2::INPUT_ATTACHMENT_READ;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::VertexInput) {
                    access_mask |= vk::AccessFlags2::VERTEX_ATTRIBUTE_READ
                        | vk::AccessFlags2::INDEX_READ;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::FragmentTests) {
                    access_mask |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::ColorOut) {
                    access_mask |= vk::AccessFlags2::COLOR_ATTACHMENT_READ
                        | vk::AccessFlags2::COLOR_ATTACHMENT_READ_NONCOHERENT_EXT;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::AccelerationStruct) {
                    access_mask |= vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::DrawIndirect) {
                    access_mask |= vk::AccessFlags2::INDIRECT_COMMAND_READ;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::Host) {
                    access_mask |= vk::AccessFlags2::HOST_READ;
                }

                if barrier_desc.dst_stage.contains(types::BarrierStage::AllCommands)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::PreRaster)
                    || barrier_desc.dst_stage.contains(types::BarrierStage::AllGraphics)
                {
                    access_mask |= vk::AccessFlags2::MEMORY_READ;
                }

                if barrier_desc.hazard_mask.contains(types::BarrierHazard::IndirectCommands) {
                    access_mask |= vk::AccessFlags2::INDIRECT_COMMAND_READ;
                }

                if barrier_desc.hazard_mask.contains(types::BarrierHazard::Descriptors) {
                    access_mask |= vk::AccessFlags2::DESCRIPTOR_BUFFER_READ_EXT;
                }

                if barrier_desc.hazard_mask.contains(types::BarrierHazard::DepthStencil) {
                    access_mask |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE;
                }

                access_mask
            };

            vk::MemoryBarrier2::default()
                .src_stage_mask(src_stage)
                .dst_stage_mask(dst_stage)
                .src_access_mask(src_access_mask)
                .dst_access_mask(dst_access_mask)
        })
        .collect::<Vec<_>>();

        let dependency_info = vk::DependencyInfo::default().memory_barriers(&barriers);
        unsafe {
            self.shared.device.handles.device
                .cmd_pipeline_barrier2(self.shared.command_buffer, &dependency_info);
        }

        Ok(())
    }
    */

    fn insert_barriers(
        &self,
        barrier_descs: &[types::BarrierDesc],
    ) -> Result<(), Box<dyn Error>> {
        let mut memory_barriers = Vec::new();
        let mut buffer_barriers = Vec::new();
        let mut image_barriers = Vec::new();

        for barrier_desc in barrier_descs {
            match &barrier_desc.barrier_type {
                types::BarrierType::Global { src_access, dst_access } => {
                    let barrier = vk::MemoryBarrier2::default()
                        .src_stage_mask(barrier_desc.src_stage.into())
                        .dst_stage_mask(barrier_desc.dst_stage.into())
                        .src_access_mask(conversion::build_access_flags(barrier_desc.src_stage, *src_access))
                        .dst_access_mask(conversion::build_access_flags(barrier_desc.dst_stage, *dst_access));

                    memory_barriers.push(barrier);
                },
                types::BarrierType::Buffer {
                    buffer,
                    src_access,
                    dst_access,
                    queue_transfer,
                } => {
                    let resources = self
                        .shared
                        .device
                        .resources
                        .read()
                        .map_err(|_| "Failed to lock device resources")?;

                    let buffer_metadata = resources.buffers.get(buffer.data()).ok_or("Failed to find buffer")?;

                    let mut barrier = vk::BufferMemoryBarrier2::default()
                        .buffer(buffer_metadata.buffer)
                        .src_stage_mask(barrier_desc.src_stage.into())
                        .dst_stage_mask(barrier_desc.dst_stage.into())
                        .src_access_mask(conversion::build_access_flags(barrier_desc.src_stage, *src_access))
                        .dst_access_mask(conversion::build_access_flags(barrier_desc.dst_stage, *dst_access))
                        .offset(0)
                        .size(vk::WHOLE_SIZE);

                    if let Some(queue_transfer) = queue_transfer {
                        let semaphore_metadata = resources
                            .semaphores
                            .get(queue_transfer.semaphore.data())
                            .ok_or("Failed to find semaphore")?;

                        let mut mutable_state = self
                            .shared
                            .mutable_state
                            .write()
                            .map_err(|_| "Failed to lock command buffer mutable state")?;

                        let semaphore_data = SemaphoreData {
                            semaphore: semaphore_metadata.semaphore,
                            value: mutable_state.frame_number,
                            stage_mask: barrier_desc.src_stage.into(),
                        };

                        if queue_transfer.src_queue == self.shared.family_index {
                            mutable_state.signal_semaphores.push(semaphore_data);
                        } else if queue_transfer.dst_queue == self.shared.family_index {
                            mutable_state.wait_semaphores.push(semaphore_data);
                        } else {
                            return Err("Queue family does not match provided source or destination".into());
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
                    let resources = self
                        .shared
                        .device
                        .resources
                        .read()
                        .map_err(|_| "Failed to lock device resources")?;

                    let image_metadata = resources.textures.get(texture.data()).ok_or("Failed to find texture")?;

                    let (src_access_mask, old_layout) = conversion::build_image_access_and_layout(*old_layout);
                    let (dst_access_mask, new_layout) = conversion::build_image_access_and_layout(*new_layout);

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
                            .ok_or("Failed to find semaphore")?;

                        let mut mutable_state = self
                            .shared
                            .mutable_state
                            .write()
                            .map_err(|_| "Failed to lock command buffer mutable state")?;

                        let semaphore_data = SemaphoreData {
                            semaphore: semaphore_metadata.semaphore,
                            value: mutable_state.frame_number,
                            stage_mask: barrier_desc.src_stage.into(),
                        };

                        if queue_transfer.src_queue == self.shared.family_index {
                            mutable_state.signal_semaphores.push(semaphore_data);
                        } else if queue_transfer.dst_queue == self.shared.family_index {
                            mutable_state.wait_semaphores.push(semaphore_data);
                        } else {
                            return Err("Queue family does not match provided source or destination".into());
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
            self.shared
                .device
                .handles
                .device
                .cmd_pipeline_barrier2(self.shared.command_buffer, &dependency_info);
        }

        Ok(())
    }

    fn copy_buffer(
        &mut self,
        copy_desc: &types::BufferCopyDesc,
    ) -> Result<(), Box<dyn Error>> {
        let regions = copy_desc
            .regions
            .iter()
            .map(|region| {
                vk::BufferCopy2::default()
                    .src_offset(region.src_offset)
                    .dst_offset(region.dst_offset)
                    .size(region.size)
            })
            .collect::<Vec<_>>();

        let resources = &self
            .shared
            .device
            .resources
            .read()
            .map_err(|_| "Failed to lock device resources")?;

        let src_metadata = resources
            .buffers
            .get(copy_desc.src_buffer.data())
            .ok_or("Failed to find src buffer for copy")?;

        let dst_metadata = resources
            .buffers
            .get(copy_desc.dst_buffer.data())
            .ok_or("Failed to find dst buffer for copy")?;

        let copy_info = vk::CopyBufferInfo2::default()
            .src_buffer(src_metadata.buffer)
            .dst_buffer(dst_metadata.buffer)
            .regions(&regions);

        unsafe {
            self.shared
                .device
                .handles
                .device
                .cmd_copy_buffer2(self.shared.command_buffer, &copy_info);
        }

        Ok(())
    }

    fn copy_texture(
        &mut self,
        upload_desc: &types::TextureCopyDesc,
    ) -> Result<(), Box<dyn Error>> {
        let resources = &self
            .shared
            .device
            .resources
            .read()
            .map_err(|_| "Failed to lock device resources")?;

        let image_metadata = resources
            .textures
            .get(upload_desc.texture.data())
            .ok_or("Failed to find src texture for copy")?;

        let buffer_metadata = resources
            .buffers
            .get(upload_desc.buffer.data())
            .ok_or("Failed to find dst buffer for copy")?;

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
            .image(image_metadata.image)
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
                .device
                .handles
                .device
                .cmd_pipeline_barrier2(self.shared.command_buffer, &dependency_info);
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
            .src_buffer(buffer_metadata.buffer)
            .dst_image(image_metadata.image)
            .dst_image_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .regions(&copy_regions);

        unsafe {
            self.shared
                .device
                .handles
                .device
                .cmd_copy_buffer_to_image2(self.shared.command_buffer, &copy_buffer_to_image_info);
        }

        Ok(())
    }

    fn dispatch_compute(
        &self,
        dispatch_desc: types::ComputeDispatchDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.shared.device.handles.device;
        let resources = &self
            .shared
            .device
            .resources
            .read()
            .map_err(|_| "Failed to lock device resources")?;

        let shader_metadata = resources
            .shaders
            .get(dispatch_desc.shader.data())
            .ok_or("Failed to find shader for compute dispatch")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.shared.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = dispatch_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.shared.command_buffer,
                    self.shared.device.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            device.cmd_dispatch(
                self.shared.command_buffer,
                dispatch_desc.workgroups[0],
                dispatch_desc.workgroups[1],
                dispatch_desc.workgroups[2],
            );
        }

        Ok(())
    }

    fn dispatch_compute_indirect(
        &self,
        dispatch_desc: types::ComputeIndirectDispatchDesc,
    ) -> Result<(), Box<dyn Error>> {
        let device = &self.shared.device.handles.device;
        let resources = &self
            .shared
            .device
            .resources
            .read()
            .map_err(|_| "Failed to lock device resources")?;

        let shader_metadata = resources
            .shaders
            .get(dispatch_desc.shader.data())
            .ok_or("Failed to find shader for indirect compute dispatch")?;

        let buffer_metadata = resources
            .buffers
            .get(dispatch_desc.indirect_buffer.data())
            .ok_or("Failed to find buffer for indirect dispatch")?;

        unsafe {
            device.cmd_bind_pipeline(
                self.shared.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                shader_metadata.pipeline,
            );

            if let Some(push_data) = dispatch_desc.push_data.as_ref() {
                device.cmd_push_constants(
                    self.shared.command_buffer,
                    self.shared.device.handles.pipeline_layout,
                    vk::ShaderStageFlags::ALL,
                    0,
                    push_data.bytes.as_slice(),
                );
            }

            device.cmd_dispatch_indirect(
                self.shared.command_buffer,
                buffer_metadata.buffer,
                dispatch_desc.indirect_offset,
            );
        }

        Ok(())
    }
}

impl Drop for CommandBufferShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan command buffer");
        unsafe {
            // Ensure all GPU work is complete before destroying resources.
            // Using device_wait_idle() rather than timeline semaphore wait because
            // if the command buffer was taken but never submitted (e.g., process
            // killed mid-frame), waiting on the timeline would hang forever.
            let _ = self.device.handles.device.device_wait_idle();
            self.device.handles.device.destroy_semaphore(self.image_acquired, None);
            self.device.handles.device.destroy_command_pool(self.command_pool, None);
        }
    }
}
