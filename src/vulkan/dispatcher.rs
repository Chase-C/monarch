use ash::vk;
use log::debug;
use std::{
    error::Error,
    sync::RwLock
};

use crate::{
    MonarchDispatcherInternal,
    temp_allocator,
    types,
};

use super::{
    frame::{ VulkanFrame, SwapchainFrame },
    resource_manager::VulkanResources,
    swapchain::VulkanSwapchain,
};

pub struct VulkanDispatcher<'a> {
    pub(crate) device:         &'a ash::Device,
    //pub(crate) resources:      &'a RwLock<VulkanResources<'a>>,
    pub(crate) resources:      &'a RwLock<VulkanResources>,
    pub(crate) capabilities:   types::DispatchCapabilities,
    pub(crate) priority:       types::Priority,
    pub(crate) queue:          vk::Queue,
    pub(crate) family_index:   u32,
    pub(crate) queue_index:    u32,
    pub(crate) temp_allocator: temp_allocator::TempAllocator,
    pub(crate) frames:         Vec<VulkanDispatchFrame>,
    pub(crate) frame_index:    usize,
}

pub(crate) struct VulkanDispatchFrame {
    pub(crate) command_pool:      vk::CommandPool,
    pub(crate) primary_buffers:   Vec<vk::CommandBuffer>,
    pub(crate) secondary_buffers: Vec<vk::CommandBuffer>,
    pub(crate) sync_objects:      SyncObjects,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SyncObjects {
    pub(crate) image_acquired:  types::Handle<types::Semaphore>,
    pub(crate) render_finished: types::Handle<types::Semaphore>,
    pub(crate) in_flight_fence: vk::Fence,
}

impl<'a> MonarchDispatcherInternal for VulkanDispatcher<'a> {
    type Swapchain<'b> = VulkanSwapchain<'b> where Self: 'b;
    type Frame<'b>     = VulkanFrame<'b>     where Self: 'b;

    fn begin_frame<'b>(
        &'b mut self,
        desc: types::BeginFrameDesc<'b, VulkanSwapchain<'b>>,
    ) -> Result<Self::Frame<'b>, Box<dyn Error>> {
        self.frame_index = (self.frame_index + 1) % self.frames.len();
        let frame = &mut self.frames[self.frame_index];

        unsafe {
            self.device.wait_for_fences(&[ frame.sync_objects.in_flight_fence ], true, std::u64::MAX)?;
            self.device.reset_fences(&[ frame.sync_objects.in_flight_fence ])?;
            self.device.reset_command_pool(frame.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
        }

        let command_buffer = frame.primary_buffers.pop().unwrap_or_else(|| unsafe {
            self.device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default()
                .command_pool(frame.command_pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1)
            ).unwrap()[0]
        });

        unsafe {
            self.device.begin_command_buffer(command_buffer, &vk::CommandBufferBeginInfo::default())?;
        }

        let swapchain = desc.swapchain.map(|swapchain| -> Result<SwapchainFrame, Box<dyn Error>> {
            let swapchain: &VulkanSwapchain = swapchain.try_into()?;

            let resources         = self.resources.read().unwrap();
            let acquire_semaphore = resources.semaphores.get(frame.sync_objects.image_acquired.key).ok_or("Unable to find semaphore")?;
            let swapchain_image   = swapchain.next_image(&acquire_semaphore)?;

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

            let barriers = [ image_memory_barrier ];
            let dependency_info = vk::DependencyInfo::default()
                .image_memory_barriers(&barriers);

            unsafe {
                self.device.cmd_pipeline_barrier2(command_buffer, &dependency_info);
            }

            Ok(SwapchainFrame {
                swapchain_image,
                swapchain:        &swapchain.swapchain,
                swapchain_loader: &swapchain.swapchain_loader,
            })
        }).transpose()?;

        Ok(VulkanFrame {
            device:         self.device,
            resources:      self.resources,
            dispatch_frame: frame,
            queue:          self.queue,
            command_buffer,
            swapchain,
        })
    }
}

impl<'a> Drop for VulkanDispatcher<'a> {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping VulkanDispatcher");
        }
    }
}
