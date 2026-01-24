use ash::khr::swapchain;
use ash::vk;
use log::debug;

use std::{
    error::Error,
    sync::{Arc, RwLock, atomic},
};

use crate::{gpu::Swapchain, types};
use super::{VulkanApi, instance::DeviceShared, surface::SurfaceShared};

#[derive(Clone)]
pub struct VulkanSwapchain {
    pub(crate) shared: Arc<SwapchainShared>,
}

pub(crate) struct SwapchainShared {
    pub(crate) device: Arc<DeviceShared>,
    pub(crate) _surface: Arc<SurfaceShared>,
    pub(crate) swapchain_loader: swapchain::Device,
    pub(crate) swapchain: vk::SwapchainKHR,
    pub(crate) image_format: vk::Format,
    pub(crate) image_usage: vk::ImageUsageFlags,
    pub(crate) _image_extent: vk::Extent2D,
    pub(crate) images: RwLock<Vec<SwapchainImage>>,
    pub(crate) recreated: atomic::AtomicBool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SwapchainImage {
    pub(crate) image: vk::Image,
    pub(crate) image_handle: types::Handle<types::Texture>,
    pub(crate) image_view: vk::ImageView,
    pub(crate) image_extent: vk::Extent2D,
    pub(crate) image_index: u32,
    pub(crate) image_rendered: vk::Semaphore,
}

impl Swapchain for VulkanSwapchain {
    type A = VulkanApi;

    fn image_format(&self) -> types::ImageFormat {
        self.shared.image_format.into()
    }

    fn image_usage(&self) -> types::ImageUsage {
        self.shared.image_usage.into()
    }
}

impl SwapchainShared {
    pub(crate) fn acquire_image(
        &self,
        acquire_semaphore: &vk::Semaphore,
    ) -> Result<SwapchainImage, Box<dyn Error>> {
        let (image_index, _) = unsafe {
            self.swapchain_loader.acquire_next_image(
                self.swapchain,
                u64::MAX,
                *acquire_semaphore,
                vk::Fence::null(),
            )?
        };

        let mut images = self.images
            .write()
            .map_err(|_| "Failed to acquire write lock on swapchain images")?;

        if let Some(index) = images.iter().position(|image| image.image_index == image_index) {
            Ok(images.swap_remove(index))
        } else {
            Err("Unable to find swapchain image for index ".to_owned() + &image_index.to_string())?
        }
    }

    pub(crate) fn push_image(
        &self,
        image: SwapchainImage,
    ) -> Result<(), Box<dyn Error>> {
        let mut images = self.images
            .write()
            .map_err(|_| "Failed to acquire write lock on swapchain images")?;

        images.push(image);
        Ok(())
    }
}

impl Drop for SwapchainShared {
    fn drop(&mut self) {
        if self.recreated.load(atomic::Ordering::Relaxed) {
            return;
        }

        debug!("Dropping Vulkan swapchain");
        let images = self.images.read().unwrap();
        unsafe {
            self.device.handles.device.device_wait_idle().unwrap();
            for image in images.iter() {
                self.device.handles.device.destroy_image_view(image.image_view, None);
                self.device.handles.device.destroy_semaphore(image.image_rendered, None);
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}
