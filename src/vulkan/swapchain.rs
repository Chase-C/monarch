use std::error::Error;

use ash::vk;
use ash::extensions::khr::Swapchain;

use crate::{
    swapchain::BackendSwapchain,
    types::{ Texture, Handle },
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct SwapchainImage {
    pub(crate) image:        vk::Image,
    pub(crate) image_handle: Handle<Texture>,
    pub(crate) image_view:   vk::ImageView,
    pub(crate) image_extent: vk::Extent2D,
    pub(crate) image_index:  u32,
}

pub(crate) struct VulkanSwapchain {
    pub(crate) device:        ash::Device,
    pub(crate) present_queue: vk::Queue,

    pub(crate) swapchain_loader: Swapchain,
    pub(crate) swapchain:        vk::SwapchainKHR,
    pub(crate) image_format:     vk::Format,
    pub(crate) image_usage:      vk::ImageUsageFlags,
    pub(crate) image_extent:     vk::Extent2D,
    pub(crate) images:           Vec<SwapchainImage>,
}

impl BackendSwapchain for VulkanSwapchain { }

impl VulkanSwapchain {
    pub(crate) fn next_image<'a>(
        &'a self,
        acquire_semaphore: &vk::Semaphore,
    ) -> Result<&'a SwapchainImage, Box<dyn Error>> {
        let (image_index, _) = unsafe {
            self.swapchain_loader.acquire_next_image(
                self.swapchain,
                std::u64::MAX,
                *acquire_semaphore,
                vk::Fence::null(),
            )?
        };

        Ok(&self.images[image_index as usize])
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
