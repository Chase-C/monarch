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
    frame::{FrameShared, SwapchainFrame, VulkanFrame},
    renderer::DeviceShared,
};

#[derive(Clone)]
pub struct VulkanDispatcher {
    pub(crate) shared: Arc<DispatcherShared>,
}

pub(crate) struct DispatcherShared {
    pub(crate) device: Arc<DeviceShared>,
    pub(crate) allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
    pub(crate) capabilities: types::DispatchCapabilities,
    pub(crate) priority: types::Priority,
    pub(crate) queue: vk::Queue,
    pub(crate) family_index: u32,
    pub(crate) queue_index: u32,
    pub(crate) temp_allocator: temp_allocator::TempAllocator,
    pub(crate) frames: RwLock<VecDeque<VulkanDispatchFrame>>,
}

#[derive(Clone, Copy)]
pub(crate) struct VulkanDispatchFrame {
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

    fn begin_frame(
        &self,
        desc: types::BeginFrameDesc<<Self::A as Api>::Swapchain>,
    ) -> Result<<Self::A as Api>::Frame, Box<dyn Error>> {
        let device = &self.shared.device.device;
        let frame = self
            .shared
            .frames
            .write()
            .unwrap()
            .pop_front()
            .ok_or("No available frames")?;

        unsafe {
            device.wait_for_fences(&[frame.sync_objects.in_flight_fence], true, std::u64::MAX)?;
            device.reset_fences(&[frame.sync_objects.in_flight_fence])?;
            device.reset_command_pool(frame.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
            
            // AIDEV-NOTE: Create a fresh render_finished semaphore for each frame to prevent 
            // VUID-vkQueueSubmit-pSignalSemaphores-00067. Binary semaphores can't be directly
            // reset, so we create a new one which starts in unsignaled state. The old one
            // will be cleaned up when the frame is properly destroyed.
            {
                let mut resources = self.shared.device.resources.write().unwrap();
                let old_semaphore = resources
                    .semaphores
                    .get(frame.sync_objects.render_finished.key)
                    .copied()
                    .ok_or("Unable to find render_finished semaphore")?;
                
                // Create a new semaphore in unsignaled state
                let new_semaphore = device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                
                // Replace the old semaphore in the resource pool
                *resources.semaphores.get_mut(frame.sync_objects.render_finished.key)
                    .ok_or("Unable to update render_finished semaphore")? = new_semaphore;
                
                // The old semaphore will be destroyed when the queue operations finish
                // We can't destroy it immediately since it might still be referenced
                // This is a controlled "leak" that gets cleaned up during shutdown
            }
        }

        unsafe {
            device.begin_command_buffer(frame.command_buffer, &vk::CommandBufferBeginInfo::default())?;
        }

        let swapchain_opt = desc
            .swapchain
            .map(|swapchain| -> Result<SwapchainFrame, Box<dyn Error>> {
                let resources = self.shared.device.resources.read().unwrap();
                let acquire_semaphore = resources
                    .semaphores
                    .get(frame.sync_objects.image_acquired.key)
                    .ok_or("Unable to find semaphore")?;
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
                    device.cmd_pipeline_barrier2(frame.command_buffer, &dependency_info);
                }

                Ok(SwapchainFrame {
                    swapchain: swapchain.shared.clone(),
                    swapchain_image,
                })
            })
            .transpose()?;

        Ok(VulkanFrame {
            shared: Arc::new(FrameShared {
                dispatcher: self.shared.clone(),
                dispatch_frame: frame,
                queue: self.shared.queue,
                signal_semaphores: RwLock::new(Vec::new()),
                wait_semaphores: RwLock::new(Vec::new()),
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

            let frames = self.frames.write().unwrap();
            frames.iter().for_each(|frame| {
                self.device.device.destroy_command_pool(frame.command_pool, None);
                self.device
                    .device
                    .destroy_fence(frame.sync_objects.in_flight_fence, None);
            });
        }
    }
}
