use ash::vk;
use ash::extensions::khr::Surface;

use crate::surface::BackendSurface;

pub struct VulkanSurface {
    pub surface_loader:       Surface,
    pub surface:              vk::SurfaceKHR,
}

impl BackendSurface for VulkanSurface {
}

impl Drop for VulkanSurface {
    fn drop(&mut self) {
        unsafe {
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}
