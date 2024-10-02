use ash::vk;
use ash::khr::swapchain;

use std::error::Error;

use crate::{
    monarch::MonarchSwapchain,
    types,
};

pub struct VulkanSwapchain<'a> {
    pub(crate) device:           &'a ash::Device,
    pub(crate) swapchain_loader: swapchain::Device,
    pub(crate) swapchain:        vk::SwapchainKHR,
    pub(crate) image_format:     vk::Format,
    pub(crate) image_usage:      vk::ImageUsageFlags,
    pub(crate) image_extent:     vk::Extent2D,
    pub(crate) images:           Vec<SwapchainImage>,
    pub(crate) recreated:        bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SwapchainImage {
    pub(crate) image:        vk::Image,
    pub(crate) image_handle: types::Handle<types::Texture>,
    pub(crate) image_view:   vk::ImageView,
    pub(crate) image_extent: vk::Extent2D,
    pub(crate) image_index:  u32,
}

pub(crate) struct SwapchainInfo {
}

impl<'a> VulkanSwapchain<'a> {
    pub(crate) fn next_image(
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

impl<'a> MonarchSwapchain for VulkanSwapchain<'a> {
    fn image_format(&self) -> types::ImageFormat {
        self.image_format.into()
    }

    fn image_usage(&self)  -> types::ImageUsage {
        self.image_usage.into()
    }
}

impl<'a> Drop for VulkanSwapchain<'a> {
    fn drop(&mut self) {
        if self.recreated {
            return;
        }

        unsafe {
            for image in self.images.iter() {
                self.device.destroy_image_view(image.image_view, None);
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}
