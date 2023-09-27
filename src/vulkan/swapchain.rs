use ash::vk;
use ash::extensions::khr::Swapchain;
use std::sync::Arc;

use crate::swapchain::MonarchSwapchain;

use super::{device::VulkanDevice, surface::VulkanSurface};

pub struct VulkanSwapchain {
    pub device:  Arc<VulkanDevice>,
    pub surface: Arc<VulkanSurface>,

    pub swapchain_loader:    Swapchain,
    pub swapchain:           vk::SwapchainKHR,
    pub present_images:      Vec<vk::Image>,
    pub present_image_views: Vec<vk::ImageView>,
}

impl MonarchSwapchain for VulkanSwapchain {
}

impl Drop for VulkanSwapchain {
    fn drop(&mut self) {
        unsafe {
            for &image_view in self.present_image_views.iter() {
                self.device.device.destroy_image_view(image_view, None);
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}
