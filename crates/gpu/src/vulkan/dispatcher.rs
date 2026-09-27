use ash::vk;
use log::{debug, warn};
use smallvec::SmallVec;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use crate::{
    Api, Dispatcher, types,
    vulkan::command_buffer::{SwapchainData, VulkanCommandBuffer},
};

use super::{
    VulkanApi,
    instance::{DeferredResource, DeviceContext, PendingDestruction},
    metadata::SemaphoreMetadata,
};

fn timestamp_duration(
    ticks: [u64; 2],
    valid_bits: u32,
    period: f32,
) -> std::time::Duration {
    assert!((1..=64).contains(&valid_bits));
    let mask = u64::MAX >> (64 - valid_bits);
    let elapsed = ticks[1].wrapping_sub(ticks[0]) & mask;
    std::time::Duration::from_secs_f64(elapsed as f64 * f64::from(period) * 1e-9)
}

#[derive(Clone)]
pub struct VulkanDispatcher {
    pub(crate) shared: Arc<DispatcherShared>,
}

pub(crate) const FRAMES_IN_FLIGHT: usize = 2;

/// One primary command buffer allocated from one command pool.
///
/// Pools are recycled by frame slot after the owning command buffer is
/// submitted or abandoned. The cache grows without a hard cap: recording N
/// command buffers concurrently for one frame allocates N pools for that slot,
/// and later frames reuse them.
pub(crate) struct CommandPoolEntry {
    pub(crate) command_pool: vk::CommandPool,
    pub(crate) command_buffer: vk::CommandBuffer,
    pub(crate) timestamps: Option<vk::QueryPool>,
    pub(crate) timed_frame: Option<u64>,
}

pub(crate) struct FrameSlot {
    /// Pools available for this frame-in-flight slot. A checked-out pool is
    /// owned by exactly one live `VulkanCommandBuffer`; returned pools are not
    /// reused until this slot is reached again after the timeline throttle.
    pub(crate) free_pools: Mutex<Vec<CommandPoolEntry>>,
    pub(crate) image_acquired: vk::Semaphore,
    pub(crate) swapchain_bound: AtomicBool,
}

impl FrameSlot {
    pub(crate) fn new(image_acquired: vk::Semaphore) -> Self {
        Self {
            free_pools: Mutex::new(Vec::new()),
            image_acquired,
            swapchain_bound: AtomicBool::new(false),
        }
    }
}

/// State shared across dispatcher operations.
/// Accesses allocator and descriptors through the DeviceContext.
pub(crate) struct DispatcherShared {
    pub(crate) device: Arc<DeviceContext>,
    pub(crate) frame_number: AtomicU64,
    /// Highest frame for which recording has begun — the highest value the
    /// timeline is expected to reach. Shared with the device's `TimelineRef`
    /// so deferred destruction snapshots a reachable value (see
    /// `instance::TimelineRef`).
    pub(crate) last_begun_frame: Arc<AtomicU64>,
    /// Highest frame completed by either GPU submit or abandoned-buffer host
    /// signal. Teardown waits on this value, not `last_begun_frame`, because a
    /// begun command buffer may be abandoned and host-signaled later by
    /// `VulkanCommandBuffer::drop`.
    pub(crate) last_submitted_frame: Arc<AtomicU64>,
    pub(crate) timeline: vk::Semaphore,
    pub(crate) _capabilities: types::DispatchCapabilities,
    pub(crate) _priority: types::Priority,
    pub(crate) queue: vk::Queue,
    /// External synchronization for Vulkan queue operations and frame-epoch
    /// handoff. Recording stays lock-free; only begin, submit/present, and
    /// abandonment cleanup serialize here.
    pub(crate) queue_lock: Mutex<()>,
    pub(crate) family_index: u32,
    pub(crate) _queue_index: u32,
    pub(crate) frame_slots: [FrameSlot; FRAMES_IN_FLIGHT],
    pub(crate) timestamp_valid_bits: u32,
    pub(crate) timestamp_period: f32,
    pub(crate) latest_timing: Mutex<Option<types::GpuTiming>>,
}

impl DispatcherShared {
    pub(crate) fn return_pool(
        &self,
        frame_slot: usize,
        pool: CommandPoolEntry,
    ) {
        self.frame_slots[frame_slot]
            .free_pools
            .lock()
            .expect("command pool freelist poisoned")
            .push(pool);
    }

    fn create_pool(&self) -> Result<CommandPoolEntry, vk::Result> {
        let pool_create_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(self.family_index)
            .flags(vk::CommandPoolCreateFlags::empty());

        let command_pool = unsafe {
            self.device
                .handles
                .device
                .create_command_pool(&pool_create_info, None)?
        };

        let buffer_create_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);

        let command_buffer = unsafe {
            self.device
                .handles
                .device
                .allocate_command_buffers(&buffer_create_info)?[0]
        };

        Ok(CommandPoolEntry {
            command_pool,
            command_buffer,
            timestamps: None,
            timed_frame: None,
        })
    }

    // The caller has observed completion on the dispatcher timeline before reading.
    fn collect_timing(
        &self,
        pool: &mut CommandPoolEntry,
    ) -> Result<(), vk::Result> {
        if let Some(frame) = pool.timed_frame {
            let mut ticks = [0u64; 2];
            unsafe {
                self.device.handles.device.get_query_pool_results(
                    pool.timestamps.expect("timed recording has a query pool"),
                    0,
                    &mut ticks,
                    vk::QueryResultFlags::TYPE_64,
                )?;
            }
            let sample = types::GpuTiming {
                frame,
                duration: timestamp_duration(ticks, self.timestamp_valid_bits, self.timestamp_period),
            };
            let mut latest = self.latest_timing.lock().expect("GPU timing lock poisoned");
            if latest.as_ref().is_none_or(|previous| previous.frame <= frame) {
                *latest = Some(sample);
            }
            pool.timed_frame = None;
        }
        Ok(())
    }

    pub(crate) fn present_abandoned_swapchain(
        &self,
        frame_slot: usize,
        swap: SwapchainData,
    ) {
        let _queue_guard = self.queue_lock.lock().expect("queue lock poisoned");
        let device = &self.device.handles.device;
        let cleanup_pool = match self.create_pool() {
            Ok(pool) => pool,
            Err(err) => {
                warn!("Failed to create cleanup command pool for abandoned swapchain image: {err:?}");
                return;
            },
        };

        let record_result = (|| -> Result<(), vk::Result> {
            unsafe {
                let begin_info =
                    vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
                device.begin_command_buffer(cleanup_pool.command_buffer, &begin_info)?;

                let image_memory_barrier = vk::ImageMemoryBarrier2::default()
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                    .src_access_mask(vk::AccessFlags2::NONE)
                    .src_stage_mask(vk::PipelineStageFlags2::NONE)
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
                device.cmd_pipeline_barrier2(cleanup_pool.command_buffer, &dependency_info);
                device.end_command_buffer(cleanup_pool.command_buffer)?;
            }
            Ok(())
        })();

        if let Err(err) = record_result {
            warn!("Failed to record abandoned swapchain cleanup: {err:?}");
            unsafe {
                device.destroy_command_pool(cleanup_pool.command_pool, None);
            }
            return;
        }

        let image_acquired = self.frame_slots[frame_slot].image_acquired;
        let wait_infos = [vk::SemaphoreSubmitInfo::default()
            .semaphore(image_acquired)
            .value(0)
            .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
        let command_infos = [vk::CommandBufferSubmitInfo::default().command_buffer(cleanup_pool.command_buffer)];
        let signal_infos = [vk::SemaphoreSubmitInfo::default()
            .semaphore(swap.swapchain_image.image_rendered)
            .value(0)
            .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
        let submit_info = vk::SubmitInfo2::default()
            .wait_semaphore_infos(&wait_infos)
            .command_buffer_infos(&command_infos)
            .signal_semaphore_infos(&signal_infos);

        let submit_result = unsafe { device.queue_submit2(self.queue, &[submit_info], vk::Fence::null()) };
        if let Err(err) = submit_result {
            warn!("Failed to submit abandoned swapchain cleanup: {err:?}");
            unsafe {
                device.destroy_command_pool(cleanup_pool.command_pool, None);
            }
            return;
        }

        if let Err(err) = unsafe { device.queue_wait_idle(self.queue) } {
            warn!("Failed waiting for abandoned swapchain cleanup: {err:?}");
        }
        unsafe {
            device.destroy_command_pool(cleanup_pool.command_pool, None);
        }

        self.remember_present_queue(&swap);
        let wait_semaphores = [swap.swapchain_image.image_rendered];
        let swapchains = [swap.swapchain.swapchain];
        let image_indices = [swap.swapchain_image.image_index];
        let present_info = vk::PresentInfoKHR::default()
            .wait_semaphores(&wait_semaphores)
            .swapchains(&swapchains)
            .image_indices(&image_indices);
        let present_result = unsafe {
            types::SwapchainError::from_present_result(
                swap.swapchain.swapchain_loader.queue_present(self.queue, &present_info),
            )
        };
        if let Err(err) = present_result {
            warn!("Failed to present abandoned swapchain image: {err}");
        }
        if let Err(err) = swap.swapchain.push_image(swap.swapchain_image) {
            warn!("Swapchain image not returned to rotation after abandonment: {err}");
        }
    }

    fn remember_present_queue(
        &self,
        swap: &SwapchainData,
    ) {
        let mut present_queues = swap
            .swapchain
            .present_queues
            .lock()
            .expect("present queue list poisoned");
        if !present_queues.contains(&self.queue) {
            present_queues.push(self.queue);
        }
    }
}

impl Dispatcher for VulkanDispatcher {
    type A = VulkanApi;

    fn begin_command_buffer(&self) -> Result<<Self::A as Api>::CommandBuffer, types::SubmitError> {
        self.shared.device.collect();
        let device = &self.shared.device.handles.device;
        let (frame_number, frame_slot, pool) = {
            let _queue_guard = self.shared.queue_lock.lock().expect("queue lock poisoned");
            let frame_number = self.shared.frame_number.load(Ordering::Relaxed);
            let frame_slot = (frame_number % FRAMES_IN_FLIGHT as u64) as usize;

            let wait_to_frame = frame_number.saturating_sub(FRAMES_IN_FLIGHT as _);
            let completed_frame = unsafe { device.get_semaphore_counter_value(self.shared.timeline)? };

            // Only block host if the GPU is falling behind.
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

            let mut pool = self.shared.frame_slots[frame_slot]
                .free_pools
                .lock()
                .expect("command pool freelist poisoned")
                .pop()
                .map(Ok)
                .unwrap_or_else(|| self.shared.create_pool())?;
            if let Err(error) = self.shared.collect_timing(&mut pool) {
                self.shared.return_pool(frame_slot, pool);
                return Err(error.into());
            }
            (frame_number, frame_slot, pool)
        };

        unsafe {
            device.reset_command_pool(pool.command_pool, vk::CommandPoolResetFlags::empty())?;
            let begin_info = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
            device.begin_command_buffer(pool.command_buffer, &begin_info)?;
        }

        // Build descriptor buffer binding infos from immutable descriptor_config (no lock needed).
        let config = &self.shared.device.descriptor_config;
        let binding_infos = config
            .descriptor_bindings
            .iter()
            .map(|(address, usage)| {
                vk::DescriptorBufferBindingInfoEXT::default()
                    .address(*address)
                    .usage(*usage)
            })
            .collect::<SmallVec<[_; 4]>>();
        let buffer_indices = config.buffer_indices.as_slice();
        let offsets = config.offsets.as_slice();

        unsafe {
            self.shared
                .device
                .handles
                .descriptor_buffer_ext
                .cmd_bind_descriptor_buffers(pool.command_buffer, &binding_infos);

            self.shared
                .device
                .handles
                .descriptor_buffer_ext
                .cmd_set_descriptor_buffer_offsets(
                    pool.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.shared.device.handles.pipeline_layout,
                    0,
                    buffer_indices,
                    offsets,
                );

            self.shared
                .device
                .handles
                .descriptor_buffer_ext
                .cmd_set_descriptor_buffer_offsets(
                    pool.command_buffer,
                    vk::PipelineBindPoint::COMPUTE,
                    self.shared.device.handles.pipeline_layout,
                    0,
                    buffer_indices,
                    offsets,
                );
        }

        // Publish before the buffer escapes: any recording that can reference
        // a resource happens after this store, so a destroy snapshotting
        // last-begun frames (via the registry lock's happens-before) always
        // waits long enough.
        self.shared.last_begun_frame.fetch_max(frame_number, Ordering::Release);

        Ok(VulkanCommandBuffer {
            dispatcher: self.shared.clone(),
            frame_number,
            frame_slot,
            pool: Some(pool),
            wait_semaphores: SmallVec::new(),
            signal_semaphores: SmallVec::new(),
            swapchain_opt: None,
            pending_timeline: Some((self.shared.timeline, frame_number)),
            swapchain_bound: false,
            timing_enabled: false,
        })
    }

    fn submit(
        &self,
        mut command_buffers: Vec<<Self::A as Api>::CommandBuffer>,
    ) -> Result<(), types::SubmitError> {
        if command_buffers.is_empty() {
            return Ok(());
        }

        if command_buffers
            .iter()
            .any(|cmd| !Arc::ptr_eq(&cmd.dispatcher, &self.shared))
        {
            return Err(types::SubmitError::ForeignCommandBuffer);
        }

        let frame_number = command_buffers[0].frame_number;
        if command_buffers.iter().any(|cmd| cmd.frame_number != frame_number) {
            return Err(types::SubmitError::MixedFrameBatch);
        }

        let swapchain_count = command_buffers.iter().filter(|cmd| cmd.swapchain_opt.is_some()).count();
        if swapchain_count > 1 {
            return Err(types::SubmitError::MultipleSwapchainsInBatch);
        }

        {
            let _queue_guard = self.shared.queue_lock.lock().expect("queue lock poisoned");
            if frame_number <= self.shared.last_submitted_frame.load(Ordering::Acquire) {
                return Err(types::SubmitError::FrameAlreadySubmitted);
            }

            for command_buffer in command_buffers.iter() {
                if let Some(swap) = command_buffer.swapchain_opt.as_ref() {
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
                            .cmd_pipeline_barrier2(command_buffer.command_buffer(), &dependency_info);
                    }
                }
            }

            let mut wait_infos = SmallVec::<[vk::SemaphoreSubmitInfo; 4]>::new();
            let mut signal_infos = SmallVec::<[vk::SemaphoreSubmitInfo; 4]>::new();
            for command_buffer in command_buffers.iter() {
                wait_infos.extend(command_buffer.wait_semaphores.iter().map(|semaphore_data| {
                    vk::SemaphoreSubmitInfo::default()
                        .semaphore(semaphore_data.semaphore)
                        .value(semaphore_data.value)
                        .stage_mask(semaphore_data.stage_mask)
                }));
                signal_infos.extend(command_buffer.signal_semaphores.iter().map(|semaphore_data| {
                    vk::SemaphoreSubmitInfo::default()
                        .semaphore(semaphore_data.semaphore)
                        .value(semaphore_data.value)
                        .stage_mask(semaphore_data.stage_mask)
                }));
            }
            signal_infos.push(
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(self.shared.timeline)
                    .value(frame_number)
                    .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
            );

            let command_infos = command_buffers
                .iter()
                .map(|command_buffer| {
                    vk::CommandBufferSubmitInfo::default().command_buffer(command_buffer.command_buffer())
                })
                .collect::<SmallVec<[_; 4]>>();

            let submit_info = vk::SubmitInfo2::default()
                .wait_semaphore_infos(&wait_infos)
                .command_buffer_infos(&command_infos)
                .signal_semaphore_infos(&signal_infos);

            let submit_result = (|| -> Result<(), vk::Result> {
                unsafe {
                    for command_buffer in command_buffers.iter() {
                        if command_buffer.timing_enabled {
                            self.shared.device.handles.device.cmd_write_timestamp2(
                                command_buffer.command_buffer(),
                                vk::PipelineStageFlags2::ALL_COMMANDS,
                                command_buffer
                                    .pool
                                    .as_ref()
                                    .expect("live command pool")
                                    .timestamps
                                    .expect("timed recording has a query pool"),
                                1,
                            );
                        }
                        self.shared
                            .device
                            .handles
                            .device
                            .end_command_buffer(command_buffer.command_buffer())?;
                    }
                    self.shared.device.handles.device.queue_submit2(
                        self.shared.queue,
                        &[submit_info],
                        vk::Fence::null(),
                    )?;
                }
                Ok(())
            })();
            if let Err(err) = submit_result {
                return Err(types::SubmitError::Vulkan(err));
            }

            for command_buffer in &mut command_buffers {
                if command_buffer.timing_enabled {
                    command_buffer.pool.as_mut().expect("live command pool").timed_frame = Some(frame_number);
                }
            }

            let swapchain_index = command_buffers.iter().position(|cmd| cmd.swapchain_opt.is_some());
            let mut swapchain_result = Ok(());
            if let Some(index) = swapchain_index {
                let swap = command_buffers[index]
                    .swapchain_opt
                    .as_ref()
                    .expect("swapchain index selected");
                self.shared.remember_present_queue(swap);

                let wait_semaphores = [swap.swapchain_image.image_rendered];
                let swapchains = [swap.swapchain.swapchain];
                let image_indices = [swap.swapchain_image.image_index];
                let present_info = vk::PresentInfoKHR::default()
                    .wait_semaphores(&wait_semaphores)
                    .swapchains(&swapchains)
                    .image_indices(&image_indices);

                swapchain_result = unsafe {
                    types::SwapchainError::from_present_result(
                        swap.swapchain
                            .swapchain_loader
                            .queue_present(self.shared.queue, &present_info),
                    )
                };
            }

            for command_buffer in command_buffers.iter_mut() {
                if let Some(swap) = command_buffer.swapchain_opt.take() {
                    let push_result = swap.swapchain.push_image(swap.swapchain_image);
                    if swapchain_result.is_err() {
                        if let Err(push_err) = push_result {
                            warn!("Swapchain image not returned to rotation after present error: {push_err}");
                        }
                    } else {
                        swapchain_result = push_result;
                    }
                }
                command_buffer.pending_timeline = None;
                command_buffer.release_swapchain_claim();
                command_buffer.return_pool();
            }

            self.shared
                .last_submitted_frame
                .fetch_max(frame_number, Ordering::Release);
            self.shared.frame_number.fetch_max(frame_number + 1, Ordering::Relaxed);

            swapchain_result.map_err(types::SubmitError::Swapchain)
        }
    }

    fn take_gpu_timing(&self) -> Result<Option<types::GpuTiming>, types::SubmitError> {
        // No queue lock: only pools on the freelists are inspected, and recording
        // pools are never there. A pool's timed frame is set before it is returned.
        let completed = unsafe {
            self.shared
                .device
                .handles
                .device
                .get_semaphore_counter_value(self.shared.timeline)?
        };
        for slot in &self.shared.frame_slots {
            let mut pools = slot.free_pools.lock().expect("command pool freelist poisoned");
            for pool in pools.iter_mut() {
                if pool.timed_frame.is_some_and(|frame| frame <= completed) {
                    self.shared.collect_timing(pool)?;
                }
            }
        }
        Ok(self
            .shared
            .latest_timing
            .lock()
            .expect("GPU timing lock poisoned")
            .take())
    }

    fn tag(&self) -> types::DispatcherTag {
        self.shared.family_index
    }
}

impl Drop for DispatcherShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan dispatcher");

        // Wait for submitted work before destroying recycled pools.
        let last_begun = self.last_begun_frame.load(Ordering::Acquire);
        let last_submitted = self.last_submitted_frame.load(Ordering::Acquire);
        let semaphores = [self.timeline];
        let values = [last_submitted];
        let wait_info = vk::SemaphoreWaitInfo::default().semaphores(&semaphores).values(&values);
        if let Err(e) = unsafe { self.device.handles.device.wait_semaphores(&wait_info, u64::MAX) } {
            warn!("Failed waiting for dispatcher timeline during drop: {:?}", e);
        }

        let completed_frame = unsafe {
            self.device
                .handles
                .device
                .get_semaphore_counter_value(self.timeline)
                .unwrap_or(last_submitted)
        };

        {
            let mut pending = self
                .device
                .pending_destruction
                .lock()
                .expect("pending destruction lock poisoned");
            self.device
                .dispatcher_timelines
                .lock()
                .expect("dispatcher timeline lock poisoned")
                .retain(|timeline| timeline.semaphore != self.timeline);

            for entry in pending.iter_mut() {
                entry
                    .timelines
                    .retain(|(semaphore, value)| *semaphore != self.timeline || *value > completed_frame);
            }

            if completed_frame < last_begun {
                pending.push(PendingDestruction {
                    payload: DeferredResource::Semaphore(SemaphoreMetadata {
                        semaphore: self.timeline,
                        _debug_name: Some("dispatcher timeline".to_string()),
                    }),
                    timelines: vec![(self.timeline, last_begun)],
                    key: None,
                });
            } else {
                unsafe {
                    self.device.handles.device.destroy_semaphore(self.timeline, None);
                }
            }
        }

        for frame_slot in &mut self.frame_slots {
            unsafe {
                self.device
                    .handles
                    .device
                    .destroy_semaphore(frame_slot.image_acquired, None);
            }
            for pool in frame_slot
                .free_pools
                .get_mut()
                .expect("command pool freelist poisoned")
                .drain(..)
            {
                unsafe {
                    if let Some(queries) = pool.timestamps {
                        self.device.handles.device.destroy_query_pool(queries, None);
                    }
                    self.device.handles.device.destroy_command_pool(pool.command_pool, None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use raw_window_handle::HasDisplayHandle;
    use winit::dpi::PhysicalSize;
    use winit::event_loop::EventLoop;
    use winit::platform::wayland::EventLoopBuilderExtWayland;
    use winit::platform::x11::EventLoopBuilderExtX11;
    use winit::window::Window;

    use crate::types::{
        BufferCopyDesc, BufferCopyRegion, BufferDesc, BufferScheme, BufferUsage, DeviceCreateDesc,
        DispatchCapabilities, DispatcherDesc, Extent2D, InstanceCreateDesc, MemoryLocation, SubmitError,
        SwapchainCreateDesc, SwapchainError,
    };
    use crate::vulkan::VulkanApi;
    use crate::{Api, CommandBuffer, Dispatcher, Instance, ResourceManager};

    #[test]
    fn gpu_timestamp_duration_handles_period_and_wrap() {
        use std::time::Duration;
        assert_eq!(
            super::timestamp_duration([100, 300], 64, 2.5),
            Duration::from_nanos(500)
        );
        assert_eq!(super::timestamp_duration([250, 5], 8, 1.0), Duration::from_nanos(11));
        assert_eq!(
            super::timestamp_duration([u64::MAX - 2, 3], 64, 1.0),
            Duration::from_nanos(6)
        );
        assert_eq!(
            super::timestamp_duration([0xff00, 0xaa0a], 8, 1.0),
            Duration::from_nanos(10)
        );
    }

    #[test]
    #[ignore = "requires a Vulkan device"]
    fn gpu_timing_reuses_queries_and_ignores_abandoned_recordings() {
        let instance = VulkanApi::initialize(InstanceCreateDesc {
            application_name: "gpu_timing_test",
            enable_validation: true,
            ..Default::default()
        })
        .unwrap();
        let devices = instance.enumerate_devices(None).unwrap();
        let selected = devices.first().expect("No suitable GPU");
        let resources = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Graphics,
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                ..Default::default()
            })
            .unwrap();
        let dispatcher = &resources.dispatchers[0];
        assert!(dispatcher.take_gpu_timing().unwrap().is_none());
        let mut first_queries = None;
        for frame in 1..=5 {
            let mut commands = dispatcher.begin_command_buffer().unwrap();
            commands.begin_gpu_timing().unwrap();
            let queries = commands.pool.as_ref().unwrap().timestamps.unwrap();
            if frame == 1 {
                first_queries = Some(queries);
            }
            if frame == 3 {
                assert_eq!(first_queries, Some(queries));
            }
            // Unsubmitted queries must not be read, even when their pool already
            // contains available results from an earlier recording.
            assert!(dispatcher.take_gpu_timing().unwrap().is_none());
            if frame == 4 {
                drop(commands);
                assert!(dispatcher.take_gpu_timing().unwrap().is_none());
                continue;
            }
            dispatcher.submit_command_buffer(commands).unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            let sample = loop {
                if let Some(sample) = dispatcher.take_gpu_timing().unwrap() {
                    break sample;
                }
                assert!(std::time::Instant::now() < deadline, "GPU timing never completed");
                std::thread::yield_now();
            };
            assert_eq!(sample.frame, frame);
            assert!(dispatcher.take_gpu_timing().unwrap().is_none());
        }
        // Frame 6: untimed submission produces no sample.
        let commands = dispatcher.begin_command_buffer().unwrap();
        dispatcher.submit_command_buffer(commands).unwrap();
        assert!(dispatcher.take_gpu_timing().unwrap().is_none());

        // Frames 7..=11: let pool recycling collect results without explicit polling. Storage
        // stays bounded and the eventual poll returns only the newest frame.
        for _ in 0..5 {
            let mut commands = dispatcher.begin_command_buffer().unwrap();
            commands.begin_gpu_timing().unwrap();
            dispatcher.submit_command_buffer(commands).unwrap();
        }
        unsafe {
            dispatcher
                .shared
                .device
                .handles
                .device
                .queue_wait_idle(dispatcher.shared.queue)
                .unwrap();
        }
        assert_eq!(dispatcher.take_gpu_timing().unwrap().unwrap().frame, 11);
        assert!(dispatcher.take_gpu_timing().unwrap().is_none());
    }

    /// GPU-gated: requires a Vulkan device. Run with
    /// `cargo test -p monarch-gpu parallel_primary_command_buffers_submit_as_one_batch -- --ignored`.
    #[test]
    #[ignore = "requires a Vulkan device"]
    fn parallel_primary_command_buffers_submit_as_one_batch() {
        let instance = VulkanApi::initialize(InstanceCreateDesc {
            application_name: "parallel_primary_command_buffers_test",
            application_version: 1,
            enable_validation: true,
            ..Default::default()
        })
        .expect("Failed to initialize instance");

        let devices = instance.enumerate_devices(None).expect("Failed to enumerate devices");
        let selected = devices.first().expect("No suitable device");
        let mut device_resources = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Graphics
                        | DispatchCapabilities::Compute
                        | DispatchCapabilities::Transfer,
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                ..Default::default()
            })
            .expect("Failed to create device");
        let dispatcher = device_resources.dispatchers[0].clone();
        let buffer_pairs = (0..3)
            .map(|i| {
                let src_name = format!("parallel_src_{i}");
                let dst_name = format!("parallel_dst_{i}");
                let src = device_resources
                    .resource_manager
                    .create_buffer(&BufferDesc {
                        debug_name: Some(&src_name),
                        size: 4,
                        usage: BufferUsage::TransferSrc,
                        location: MemoryLocation::CpuToGpu,
                        scheme: BufferScheme::Managed,
                    })
                    .expect("create src buffer");
                let dst = device_resources
                    .resource_manager
                    .create_buffer(&BufferDesc {
                        debug_name: Some(&dst_name),
                        size: 4,
                        usage: BufferUsage::TransferDst | BufferUsage::Storage,
                        location: MemoryLocation::GpuOnly,
                        scheme: BufferScheme::Managed,
                    })
                    .expect("create dst buffer");
                (src, dst)
            })
            .collect::<Vec<_>>();

        let handles = buffer_pairs
            .into_iter()
            .map(|(src, dst)| {
                let dispatcher = dispatcher.clone();
                thread::spawn(move || {
                    let mut command_buffer = dispatcher.begin_command_buffer().expect("begin command buffer");
                    command_buffer
                        .copy_buffer(&BufferCopyDesc {
                            src_buffer: src,
                            dst_buffer: dst,
                            regions: &[BufferCopyRegion {
                                src_offset: 0,
                                dst_offset: 0,
                                size: 4,
                            }],
                        })
                        .expect("record copy");
                    command_buffer
                })
            })
            .collect::<Vec<_>>();

        let command_buffers = handles
            .into_iter()
            .map(|handle| handle.join().expect("recording thread panicked"))
            .collect::<Vec<_>>();

        dispatcher.submit(command_buffers).expect("batch submit");
    }

    /// GPU-gated: requires a display and a Vulkan device. Run with
    /// `cargo test -p monarch-gpu out_of_date_present_returns_pool_and_next_frame_submits -- --ignored`.
    #[test]
    #[ignore = "requires a display and a Vulkan device"]
    fn out_of_date_present_returns_pool_and_next_frame_submits() {
        let mut builder = EventLoop::builder();
        EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
        EventLoopBuilderExtWayland::with_any_thread(&mut builder, true);
        let event_loop = builder.build().expect("Failed to create event loop");
        #[allow(deprecated)]
        let window = event_loop
            .create_window(Window::default_attributes().with_title("out-of-date pool return test"))
            .expect("Failed to create window");

        let instance = VulkanApi::initialize(InstanceCreateDesc {
            application_name: "out_of_date_pool_return_test",
            application_version: 1,
            raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
            enable_validation: true,
        })
        .expect("Failed to initialize instance");
        let surface = instance.create_surface(&window).expect("Failed to create surface");
        let devices = instance
            .enumerate_devices(Some(&surface))
            .expect("Failed to enumerate devices");
        let selected = devices.first().expect("No suitable device");
        let device_resources = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Present,
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                ..Default::default()
            })
            .expect("Failed to create device");
        let dispatcher = device_resources.dispatchers[0].clone();
        let resource_manager = device_resources.resource_manager;

        let initial_extent = Extent2D {
            width: window.inner_size().width,
            height: window.inner_size().height,
        };
        let mut desc = SwapchainCreateDesc::new(resource_manager.clone(), surface.clone());
        desc.extent = initial_extent;
        let swapchain = instance.create_swapchain(desc).expect("Failed to create swapchain");

        let mut command_buffer = dispatcher.begin_command_buffer().expect("begin command buffer");
        command_buffer
            .bind_swapchain(&swapchain)
            .expect("bind swapchain before resize");

        let resized = PhysicalSize::new(
            initial_extent.width.saturating_add(64),
            initial_extent.height.saturating_add(64),
        );
        let _ = window.request_inner_size(resized);

        let result = dispatcher.submit_command_buffer(command_buffer);
        assert!(
            matches!(
                result,
                Err(SubmitError::Swapchain(
                    SwapchainError::OutOfDate | SwapchainError::Suboptimal
                ))
            ),
            "resize between acquire and submit did not force an out-of-date/suboptimal present"
        );
        assert_eq!(
            dispatcher.shared.frame_slots[1]
                .free_pools
                .lock()
                .expect("pool freelist poisoned")
                .len(),
            1,
            "present error did not return the checked-out pool"
        );

        let mut desc = SwapchainCreateDesc::new(resource_manager, surface);
        desc.extent = Extent2D {
            width: resized.width,
            height: resized.height,
        };
        desc.old_swapchain = Some(swapchain);
        let swapchain = instance.create_swapchain(desc).expect("Failed to recreate swapchain");

        let mut next = dispatcher.begin_command_buffer().expect("begin next command buffer");
        next.bind_swapchain(&swapchain).expect("bind recreated swapchain");
        dispatcher
            .submit_command_buffer(next)
            .expect("submit after out-of-date cleanup");
    }
}
