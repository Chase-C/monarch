use std::error::Error;

use ash::vk;
use ash::extensions::khr::Swapchain;

use crate::{
    swapchain::{ BackendSwapchain, BackendFrame },
    types::{ Texture, Handle },
};

pub(crate) struct VulkanFrame {
    pub(crate) image:           vk::Image,
    pub(crate) image_handle:    Handle<Texture>,
    pub(crate) image_view:      vk::ImageView,
    pub(crate) image_extent:    vk::Extent2D,
    pub(crate) image_aquired:   vk::Semaphore,
    pub(crate) render_finished: vk::Semaphore,
    pub(crate) in_flight_fence: vk::Fence,
}

pub(crate) struct VulkanSwapchain {
    pub(crate) device:  ash::Device,

    pub(crate) swapchain_loader: Swapchain,
    pub(crate) swapchain:        vk::SwapchainKHR,
    pub(crate) image_format:     vk::Format,
    pub(crate) image_usage:      vk::ImageUsageFlags,
    pub(crate) image_extent:     vk::Extent2D,
    pub(crate) frames:           Vec<VulkanFrame>,
    pub(crate) current_frame:    u32,
}

impl BackendSwapchain for VulkanSwapchain { }
impl BackendFrame for VulkanFrame { }

impl VulkanSwapchain {
    pub(crate) fn next_frame(
        &mut self,
    ) -> Result<&VulkanFrame, Box<dyn Error>> {
        let frame = &self.frames[self.current_frame as usize];

        unsafe {
            self.device.wait_for_fences(&[frame.in_flight_fence], true, std::u64::MAX)?;
            self.device.reset_fences(&[frame.in_flight_fence])?;
        }

        self.current_frame = (self.current_frame + 1) % self.frames.len() as u32;
        Ok(frame)
    }
}

impl Drop for VulkanSwapchain {
    fn drop(&mut self) {
        unsafe {
            for &frame in self.frames.iter() {
                self.device.destroy_image_view(frame.image_view, None);
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}
