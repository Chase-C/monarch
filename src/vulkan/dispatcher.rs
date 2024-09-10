use ash::vk;
use std::{
    error::Error,
    sync::{ Arc, RwLock },
};

use crate::{
    MonarchDispatcherInternal,
    MonarchFrameInternal,
    temp_allocator,
    types,
};

use super::{
    frame::{ VulkanFrame, SwapchainFrame },
    resource_manager::VulkanResources,
    swapchain::VulkanSwapchain,
};

pub struct VulkanDispatcher {
    pub(crate) device:         Arc<ash::Device>,
    pub(crate) resources:      Arc<RwLock<VulkanResources>>,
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

impl MonarchDispatcherInternal for VulkanDispatcher {
    //type Frame     = VulkanFrame<'a>;
    type Swapchain = VulkanSwapchain;

    fn begin_frame<'a>(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, VulkanSwapchain>,
    ) -> Result<impl MonarchFrameInternal + 'a, Box<dyn Error>> {
        let device    = &self.device;
        let resources = &self.resources;
        let queue     = self.queue;

        self.frame_index = (self.frame_index + 1) % self.frames.len();
        let frame = &mut self.frames[self.frame_index];

        unsafe {
            device.wait_for_fences(&[ frame.sync_objects.in_flight_fence ], true, std::u64::MAX)?;
            device.reset_fences(&[ frame.sync_objects.in_flight_fence ])?;
            device.reset_command_pool(frame.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
        }

        let command_buffer = frame.primary_buffers.pop().unwrap_or_else(|| unsafe {
            device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::builder()
                .command_pool(frame.command_pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1)
            ).unwrap()[0]
        });

        unsafe {
            device.begin_command_buffer(command_buffer, &vk::CommandBufferBeginInfo::builder())?;
        }

        let swapchain = desc.swapchain.map(|swapchain| -> Result<SwapchainFrame, Box<dyn Error>> {
            let swapchain: &VulkanSwapchain = swapchain.try_into()?;
            let resources         = resources.read().unwrap();
            let acquire_semaphore = resources.semaphores.get(frame.sync_objects.image_acquired.key).ok_or("Unable to find semaphore")?;
            let swapchain_image   = swapchain.next_image(&acquire_semaphore)?;

            let image_memory_barrier = vk::ImageMemoryBarrier2::builder()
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
                })
                .build();

            let barriers = [ image_memory_barrier ];
            let dependency_info = vk::DependencyInfo::builder()
                .image_memory_barriers(&barriers);

            unsafe {
                device.cmd_pipeline_barrier2(command_buffer, &dependency_info);
            }

            Ok(SwapchainFrame {
                swapchain_image,
                swapchain:        &swapchain.swapchain_info.swapchain,
                swapchain_loader: &swapchain.swapchain_info.swapchain_loader,
            })
        }).transpose()?;

        Ok(VulkanFrame {
            device,
            resources,
            dispatch_frame: frame,
            queue,
            command_buffer,
            swapchain,
        })
    }
}
