use ash::vk;
use log::debug;
use std::{
    collections::VecDeque,
    error::Error,
    sync::{Arc, RwLock},
};

use crate::{Api, Dispatcher, allocate, temp_allocator, types};

use super::{
    VulkanApi,
    allocate::VulkanAllocator,
    span::{SpanShared, SwapchainSpan, VulkanSpan},
    renderer::DeviceShared,
};

#[derive(Clone)]
pub struct VulkanDispatcher {
    pub(crate) shared: Arc<DispatcherShared>,
}

pub(crate) struct DispatcherShared {
    pub(crate) device: Arc<DeviceShared>,
    pub(crate) allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
    pub(crate) _capabilities: types::DispatchCapabilities,
    pub(crate) _priority: types::Priority,
    pub(crate) queue: vk::Queue,
    pub(crate) family_index: u32,
    pub(crate) _queue_index: u32,
    pub(crate) temp_allocator_pool: RwLock<Vec<temp_allocator::TempAllocator>>,
    pub(crate) temp_allocator_block_size: u32,
    pub(crate) spans: RwLock<VecDeque<VulkanDispatchSpan>>,
}

#[derive(Clone, Copy)]
pub(crate) struct VulkanDispatchSpan {
    pub(crate) command_pool: vk::CommandPool,
    pub(crate) command_buffer: vk::CommandBuffer,
    //pub(crate) secondary_buffers: Vec<vk::CommandBuffer>,
    pub(crate) sync_objects: SyncObjects,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SyncObjects {
    pub(crate) image_acquired: types::Handle<types::Semaphore>,
    pub(crate) render_finished: types::Handle<types::Semaphore>,
    pub(crate) in_flight_fence: vk::Fence,
}

impl Dispatcher for VulkanDispatcher {
    type A = VulkanApi;

    fn begin_span(
        &self,
        desc: types::BeginSpanDesc<<Self::A as Api>::Swapchain>,
    ) -> Result<<Self::A as Api>::Span, Box<dyn Error>> {
        let device = &self.shared.device.device;
        let span = self
            .shared
            .spans
            .write()
            .unwrap()
            .pop_front()
            .ok_or("No available spans")?;

        unsafe {
            device.wait_for_fences(&[span.sync_objects.in_flight_fence], true, u64::MAX)?;
            device.reset_fences(&[span.sync_objects.in_flight_fence])?;
            device.reset_command_pool(span.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
        }

        unsafe {
            device.begin_command_buffer(span.command_buffer, &vk::CommandBufferBeginInfo::default())?;
        }

        // Acquire a TempAllocator from the pool or create a new one
        let temp_allocator = {
            let mut pool = self.shared.temp_allocator_pool.write().unwrap();
            if let Some(mut allocator) = pool.pop() {
                allocator.reset();
                allocator
            } else {
                temp_allocator::TempAllocator::new(
                    self.shared.temp_allocator_block_size,
                    self.shared.device.clone(),
                    self.shared.allocator.clone(),
                )?
            }
        };

        let swapchain_opt = desc
            .swapchain
            .map(|swapchain| -> Result<SwapchainSpan, Box<dyn Error>> {
                let acquire_semaphore: vk::Semaphore = span.sync_objects.image_acquired.into();
                let swapchain_image = swapchain.shared.pop_next_image(&acquire_semaphore)?;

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
                    device.cmd_pipeline_barrier2(span.command_buffer, &dependency_info);
                }

                Ok(SwapchainSpan {
                    swapchain: swapchain.shared.clone(),
                    swapchain_image,
                })
            })
            .transpose()?;

        #[allow(clippy::arc_with_non_send_sync)]
        Ok(VulkanSpan {
            shared: Arc::new(SpanShared {
                dispatcher: self.shared.clone(),
                dispatch_span: span,
                queue: self.shared.queue,
                signal_semaphores: RwLock::new(Vec::new()),
                wait_semaphores: RwLock::new(Vec::new()),
                temp_allocator: RwLock::new(temp_allocator),
                swapchain_opt,
            }),
        })
    }

    fn tag(&self) -> types::DispatcherTag {
        self.shared.family_index
    }
}

impl Drop for DispatcherShared {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping Vulkan dispatcher");
            self.device.device.device_wait_idle().unwrap();

            let spans = self.spans.read().unwrap();
            spans.iter().for_each(|span| {
                self.device.device.destroy_command_pool(span.command_pool, None);
                self.device
                    .device
                    .destroy_fence(span.sync_objects.in_flight_fence, None);
            });
        }
    }
}
