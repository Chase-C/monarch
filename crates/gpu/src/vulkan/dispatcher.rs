use ash::vk;
use log::{debug, warn};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

use crate::{
    Api, Dispatcher, types,
    vulkan::command_buffer::{SemaphoreData, VulkanCommandBuffer},
};

use super::{VulkanApi, instance::DeviceContext};

#[derive(Clone)]
pub struct VulkanDispatcher {
    pub(crate) shared: Arc<DispatcherShared>,
}

pub(crate) const NUM_COMMAND_BUFFERS: usize = 2;

/// State shared across dispatcher operations.
/// Accesses allocator and descriptors through the DeviceContext.
pub(crate) struct DispatcherShared {
    pub(crate) device: Arc<DeviceContext>,
    pub(crate) frame_number: AtomicU64,
    pub(crate) timeline: vk::Semaphore,
    pub(crate) _capabilities: types::DispatchCapabilities,
    pub(crate) _priority: types::Priority,
    pub(crate) queue: vk::Queue,
    pub(crate) family_index: u32,
    pub(crate) _queue_index: u32,
    pub(crate) command_buffers: [Mutex<Option<VulkanCommandBuffer>>; NUM_COMMAND_BUFFERS],
}

impl Dispatcher for VulkanDispatcher {
    type A = VulkanApi;

    fn begin_command_buffer(&self) -> Result<<Self::A as Api>::CommandBuffer, types::SubmitError> {
        let frame_number = self.shared.frame_number.load(Ordering::Relaxed);
        let device = &self.shared.device.handles.device;
        let command_idx = (frame_number % NUM_COMMAND_BUFFERS as u64) as usize;
        let command_buffer = self.shared.command_buffers[command_idx]
            .lock()
            .expect("command buffer mutex poisoned")
            .take()
            .ok_or(types::SubmitError::NoAvailableCommandBuffer)?;

        let wait_to_frame = frame_number.saturating_sub(NUM_COMMAND_BUFFERS as _);
        let completed_frame = unsafe { device.get_semaphore_counter_value(self.shared.timeline)? };

        // Only block host if the GPU is falling behind
        if completed_frame < wait_to_frame {
            let semaphores = [self.shared.timeline];
            let values = [wait_to_frame];
            let wait_info = vk::SemaphoreWaitInfo::default().semaphores(&semaphores).values(&values);

            warn!(
                "VulkanDispatcher: GPU is falling behind, waiting (completed_frame: {}, wait_to_frame: {})",
                completed_frame, wait_to_frame
            );
            unsafe {
                device.wait_semaphores(&wait_info, u64::MAX)?;
            }
        }

        unsafe {
            device.reset_command_pool(
                command_buffer.shared.command_pool,
                vk::CommandPoolResetFlags::RELEASE_RESOURCES,
            )?;

            device.begin_command_buffer(
                command_buffer.shared.command_buffer,
                &vk::CommandBufferBeginInfo::default(),
            )?;
        }

        // Build descriptor buffer binding infos using immutable descriptor_config (no lock needed!)
        // Set 0: samplers, Set 1: sampled images, Set 2: storage images, Set 3: accel structs (optional)
        let config = &self.shared.device.descriptor_config;

        let mut binding_infos = vec![
            vk::DescriptorBufferBindingInfoEXT::default()
                .address(config.samplers_address)
                .usage(vk::BufferUsageFlags::SAMPLER_DESCRIPTOR_BUFFER_EXT),
            vk::DescriptorBufferBindingInfoEXT::default()
                .address(config.sampled_images_address)
                .usage(vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT),
            vk::DescriptorBufferBindingInfoEXT::default()
                .address(config.storage_images_address)
                .usage(vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT),
        ];

        let mut buffer_indices: Vec<u32> = vec![0, 1, 2];
        let mut offsets: Vec<u64> = vec![0, 0, 0];

        if let Some(accel_address) = config.accel_structs_address {
            binding_infos.push(
                vk::DescriptorBufferBindingInfoEXT::default()
                    .address(accel_address)
                    .usage(vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT),
            );
            buffer_indices.push(3);
            offsets.push(0);
        }

        unsafe {
            self.shared
                .device
                .handles
                .descriptor_buffer_ext
                .cmd_bind_descriptor_buffers(command_buffer.shared.command_buffer, &binding_infos);
        }

        unsafe {
            self.shared
                .device
                .handles
                .descriptor_buffer_ext
                .cmd_set_descriptor_buffer_offsets(
                    command_buffer.shared.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.shared.device.handles.pipeline_layout,
                    0,
                    &buffer_indices,
                    &offsets,
                );

            self.shared
                .device
                .handles
                .descriptor_buffer_ext
                .cmd_set_descriptor_buffer_offsets(
                    command_buffer.shared.command_buffer,
                    vk::PipelineBindPoint::COMPUTE,
                    self.shared.device.handles.pipeline_layout,
                    0,
                    &buffer_indices,
                    &offsets,
                );
        }

        {
            let mut mutable_state = command_buffer
                .shared
                .mutable_state
                .write()
                .expect("command buffer state lock poisoned");

            mutable_state.frame_number = frame_number;
            mutable_state.signal_semaphores.clear();
            mutable_state.wait_semaphores.clear();
            mutable_state.swapchain_opt = None;

            mutable_state.signal_semaphores.push(SemaphoreData {
                semaphore: self.shared.timeline,
                value: frame_number,
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
            });
        }

        Ok(command_buffer)
    }

    fn submit_command_buffer(
        &self,
        command_buffer: <Self::A as Api>::CommandBuffer,
    ) -> Result<(), types::SubmitError> {
        let mut mutable_state = command_buffer
            .shared
            .mutable_state
            .write()
            .expect("command buffer state lock poisoned");

        if let Some(swap) = mutable_state.swapchain_opt.as_ref() {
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

            let barrier = [image_memory_barrier];
            let dependency_info = vk::DependencyInfo::default().image_memory_barriers(&barrier);

            unsafe {
                self.shared
                    .device
                    .handles
                    .device
                    .cmd_pipeline_barrier2(command_buffer.shared.command_buffer, &dependency_info);
            }
        }

        let wait_infos = mutable_state
            .wait_semaphores
            .iter()
            .map(|semaphore_data| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(semaphore_data.semaphore)
                    .value(semaphore_data.value)
                    .stage_mask(semaphore_data.stage_mask)
            })
            .collect::<Vec<_>>();

        let signal_infos = mutable_state
            .signal_semaphores
            .iter()
            .map(|semaphore_data| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(semaphore_data.semaphore)
                    .value(semaphore_data.value)
                    .stage_mask(semaphore_data.stage_mask)
            })
            .collect::<Vec<_>>();

        let command_infos =
            [vk::CommandBufferSubmitInfo::default().command_buffer(command_buffer.shared.command_buffer)];

        let submit_info = vk::SubmitInfo2::default()
            .wait_semaphore_infos(&wait_infos)
            .command_buffer_infos(&command_infos)
            .signal_semaphore_infos(&signal_infos);

        unsafe {
            self.shared
                .device
                .handles
                .device
                .end_command_buffer(command_buffer.shared.command_buffer)?;
            self.shared
                .device
                .handles
                .device
                .queue_submit2(self.shared.queue, &[submit_info], vk::Fence::null())?;
        }

        let mut swapchain_result = Ok(());
        if let Some(swap) = mutable_state.swapchain_opt.as_ref() {
            let wait_semaphors = [swap.swapchain_image.image_rendered];
            let swapchains = [swap.swapchain.swapchain];
            let image_indices = [swap.swapchain_image.image_index];
            let present_info = vk::PresentInfoKHR::default()
                .wait_semaphores(&wait_semaphors) // &base.rendering_complete_semaphore)
                .swapchains(&swapchains)
                .image_indices(&image_indices);

            swapchain_result = unsafe {
                types::SwapchainError::from_present_result(
                    swap.swapchain
                        .swapchain_loader
                        .queue_present(self.shared.queue, &present_info),
                )
            };

            let push_result = swap.swapchain.push_image(swap.swapchain_image);
            if swapchain_result.is_err() {
                if let Err(push_err) = push_result {
                    warn!("Swapchain image not returned to rotation after present error: {push_err}");
                }
            } else {
                swapchain_result = push_result;
            }
        }

        mutable_state.swapchain_opt = None;

        self.shared
            .frame_number
            .fetch_max(mutable_state.frame_number + 1, Ordering::Relaxed);
        drop(mutable_state);

        let buffer_idx = command_buffer.shared.buffer_index;
        self.shared.command_buffers[buffer_idx]
            .lock()
            .expect("command buffer mutex poisoned")
            .replace(command_buffer);

        swapchain_result.map_err(types::SubmitError::Swapchain)
    }

    fn tag(&self) -> types::DispatcherTag {
        self.shared.family_index
    }
}

impl Drop for DispatcherShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan dispatcher");
        unsafe {
            self.device.handles.device.device_wait_idle().unwrap();
            self.device.handles.device.destroy_semaphore(self.timeline, None);
        }
    }
}
