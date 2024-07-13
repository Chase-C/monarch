use std::{
    error::Error,
    sync::Arc,
};

use ash::vk;
use ash::extensions::khr;

use crate::{
    monarch::MonarchSwapchain,
    types,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct SwapchainImage {
    pub(crate) image:        vk::Image,
    pub(crate) image_handle: types::Handle<types::Texture>,
    pub(crate) image_view:   vk::ImageView,
    pub(crate) image_extent: vk::Extent2D,
    pub(crate) image_index:  u32,
}

pub(crate) struct SwapchainInfo {
    pub(crate) swapchain_loader: khr::Swapchain,
    pub(crate) swapchain:        vk::SwapchainKHR,
}

pub struct VulkanSwapchain {
    pub(crate) swapchain_info: Arc<SwapchainInfo>,
    pub(crate) image_format:   vk::Format,
    pub(crate) image_usage:    vk::ImageUsageFlags,
    pub(crate) image_extent:   vk::Extent2D,
    pub(crate) images:         Vec<SwapchainImage>,
}

impl VulkanSwapchain {
    pub(crate) fn next_image<'a>(
        &'a self,
        acquire_semaphore: &vk::Semaphore,
    ) -> Result<&'a SwapchainImage, Box<dyn Error>> {
        let (image_index, _) = unsafe {
            self.swapchain_info.swapchain_loader.acquire_next_image(
                self.swapchain_info.swapchain,
                std::u64::MAX,
                *acquire_semaphore,
                vk::Fence::null(),
            )?
        };

        Ok(&self.images[image_index as usize])
    }
}

impl MonarchSwapchain for VulkanSwapchain {
    fn image_format(&self) -> types::ImageFormat {
        self.image_format.into()
    }

    fn image_usage(&self)  -> types::ImageUsage {
        self.image_usage.into()
    }
}
