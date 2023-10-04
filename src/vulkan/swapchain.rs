use ash::vk;
use ash::extensions::khr::Swapchain;

use crate::swapchain::BackendSwapchain;

pub struct VulkanSwapchain {
    pub device:  ash::Device,

    pub swapchain_loader:    Swapchain,
    pub swapchain:           vk::SwapchainKHR,
    pub present_images:      Vec<vk::Image>,
    pub present_image_views: Vec<vk::ImageView>,
}

impl BackendSwapchain for VulkanSwapchain {
}

impl Drop for VulkanSwapchain {
    fn drop(&mut self) {
        unsafe {
            for &image_view in self.present_image_views.iter() {
                self.device.destroy_image_view(image_view, None);
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}
