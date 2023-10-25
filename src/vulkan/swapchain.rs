use std::error::Error;

use ash::vk;
use ash::extensions::khr::Swapchain;

use crate::{
    swapchain::{ BackendSwapchain, BackendFrame },
    types::{ Texture, Handle },
};

#[derive(Clone, Copy)]
pub(crate) struct VulkanFrame<'a> {
    pub(crate) image_index:     u32,
    pub(crate) swapchain_image: &'a SwapchainImage,
    pub(crate) sync_objects:    &'a SyncObjects,
}

pub(crate) struct SwapchainImage {
    pub(crate) image:        vk::Image,
    pub(crate) image_handle: Handle<Texture>,
    pub(crate) image_view:   vk::ImageView,
    pub(crate) image_extent: vk::Extent2D,
}

pub(crate) struct SyncObjects {
    pub(crate) image_acquired:  vk::Semaphore,
    pub(crate) render_finished: vk::Semaphore,
    pub(crate) in_flight_fence: vk::Fence,
}

pub(crate) struct VulkanSwapchain {
    pub(crate) device:        ash::Device,
    pub(crate) present_queue: vk::Queue,

    pub(crate) swapchain_loader:   Swapchain,
    pub(crate) swapchain:          vk::SwapchainKHR,
    pub(crate) image_format:       vk::Format,
    pub(crate) image_usage:        vk::ImageUsageFlags,
    pub(crate) image_extent:       vk::Extent2D,
    pub(crate) images:             Vec<SwapchainImage>,
    pub(crate) sync_objects:       Vec<SyncObjects>,
    pub(crate) sync_index:         usize,
}

impl BackendSwapchain for VulkanSwapchain { }
impl<'a> BackendFrame for VulkanFrame<'a> { }

impl VulkanSwapchain {
    pub(crate) fn next_frame<'a>(
        &'a mut self,
    ) -> Result<VulkanFrame<'a>, Box<dyn Error>> {
        let sync_objects = &self.sync_objects[self.sync_index];
        self.sync_index = (self.sync_index + 1) % self.sync_objects.len();

        let (image_index, _) = unsafe {
            self.device.wait_for_fences(&[ sync_objects.in_flight_fence ], true, std::u64::MAX)?;
            self.device.reset_fences(&[ sync_objects.in_flight_fence ])?;
            self.swapchain_loader.acquire_next_image(
                self.swapchain,
                std::u64::MAX,
                sync_objects.image_acquired,
                vk::Fence::null(),
            )?
        };

        let swapchain_image = &self.images[image_index as usize];
        Ok(VulkanFrame {
            image_index,
            swapchain_image,
            sync_objects,
        })         
    }

    pub(crate) fn present_frame(
        &mut self,
        frame: VulkanFrame,
    ) -> Result<(), Box<dyn Error>> {
        let wait_semaphores = [ frame.sync_objects.render_finished ];
        let swapchains      = [ self.swapchain ];
        let image_indices   = [ frame.image_index ];

        let present_info = vk::PresentInfoKHR::builder()
            .wait_semaphores(&wait_semaphores)
            .swapchains(&swapchains)
            .image_indices(&image_indices);

        unsafe {
            self.swapchain_loader.queue_present(
                self.present_queue,
                &present_info,
            )?;
        }

        Ok(())
    }
}

impl Drop for VulkanSwapchain {
    fn drop(&mut self) {
        unsafe {
            for image in self.images.iter() {
                self.device.destroy_image_view(image.image_view, None);
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}
