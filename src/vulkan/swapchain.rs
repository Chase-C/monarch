use std::{
    error::Error,
    sync::Arc,
};

use ash::vk;
use ash::extensions::khr;

use crate::{
    monarch::{ MonarchSwapchain, SwapchainVariant },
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

pub(crate) struct SwapchainInfo {
    pub(crate) swapchain_loader: khr::Swapchain,
    pub(crate) swapchain:        vk::SwapchainKHR,
}

pub(crate) struct VulkanSwapchain {
    pub(crate) swapchain_info: Arc<SwapchainInfo>,
    pub(crate) present_queue:  vk::Queue,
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

impl<'a> TryFrom<&'a MonarchSwapchain> for &'a VulkanSwapchain {
    type Error = Box<dyn Error>;

    fn try_from(swapchain: &'a MonarchSwapchain) -> Result<Self, Self::Error> {
        match &swapchain.0 {
            SwapchainVariant::Vulkan(swapchain) => Ok(&swapchain),
            //_ => Err("swapchain is not a Vulkan swapchain".into()),
        }
    }
}
