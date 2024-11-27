use ash::vk;
use std::{
    collections::VecDeque,
    error::Error,
    sync::RwLock,
};

use crate::{
    temp_allocator, types, Api, DispatcherInternal
};

use super::{
    frame::{ SwapchainFrame, VulkanFrame },
    resource_manager::VulkanResources,
    swapchain::VulkanSwapchain,
    VulkanApi,
};

pub struct VulkanDispatcher<'a> {
    pub(crate) device:         &'a ash::Device,
    pub(crate) resources:      &'a RwLock<VulkanResources>,
    pub(crate) capabilities:   types::DispatchCapabilities,
    pub(crate) priority:       types::Priority,
    pub(crate) queue:          vk::Queue,
    pub(crate) family_index:   u32,
    pub(crate) queue_index:    u32,
    pub(crate) temp_allocator: temp_allocator::TempAllocator,
    pub(crate) frames:         RwLock<VecDeque<VulkanDispatchFrame>>,
}

pub(crate) struct VulkanDispatchFrame {
    pub(crate) command_pool:      vk::CommandPool,
    pub(crate) command_buffer:    vk::CommandBuffer,
    //pub(crate) secondary_buffers: Vec<vk::CommandBuffer>,
    pub(crate) sync_objects:      SyncObjects,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SyncObjects {
    pub(crate) image_acquired:  types::Handle<types::Semaphore>,
    pub(crate) render_finished: types::Handle<types::Semaphore>,
    pub(crate) in_flight_fence: vk::Fence,
}

impl<'a> DispatcherInternal for VulkanDispatcher<'a> {
    type A = VulkanApi;

    fn begin_frame<'b>(
        &'b mut self,
        desc: types::BeginFrameDesc<'b, VulkanSwapchain<'b>>,
    ) -> Result<<Self::A as Api>::Frame<'b>, Box<dyn Error>> {
        let device = &self.device;
        let frame  = self.frames.write().unwrap().pop_front().unwrap();

        unsafe {
            device.wait_for_fences(&[ frame.sync_objects.in_flight_fence ], true, std::u64::MAX)?;
            device.reset_fences(&[ frame.sync_objects.in_flight_fence ])?;
            device.reset_command_pool(frame.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
        }

        unsafe {
            device.begin_command_buffer(frame.command_buffer, &vk::CommandBufferBeginInfo::default())?;
        }

        let swapchain_opt = desc.swapchain.map(|swapchain| -> Result<SwapchainFrame, Box<dyn Error>> {
            let swapchain: &VulkanSwapchain = swapchain.try_into()?;

            let resources         = self.resources.read().unwrap();
            let acquire_semaphore = resources.semaphores.get(frame.sync_objects.image_acquired.key).ok_or("Unable to find semaphore")?;
            let swapchain_image   = swapchain.pop_next_image(&acquire_semaphore)?;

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
                device.cmd_pipeline_barrier2(frame.command_buffer, &dependency_info);
            }

            Ok(SwapchainFrame {
                swapchain_image,
                swapchain:        &swapchain.swapchain,
                swapchain_loader: &swapchain.swapchain_loader,
            })
        }).transpose()?;

        Ok(VulkanFrame {
            device:           &self.device,
            resources:        &self.resources,
            dispatch_frame:   frame,
            queue:            self.queue,
            swapchain_opt,
        })
    }
}
