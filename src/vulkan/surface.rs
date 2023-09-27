use std::sync::Arc;

use ash::vk;
use ash::extensions::khr::Surface;

use crate::surface::MonarchSurface;

use super::renderer::VulkanRenderer;

pub struct VulkanSurface {
    pub renderer: Arc<VulkanRenderer>,

    pub surface_loader:       Surface,
    pub surface:              vk::SurfaceKHR,
}

impl MonarchSurface for VulkanSurface {
}

impl Drop for VulkanSurface {
    fn drop(&mut self) {
        unsafe {
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}
