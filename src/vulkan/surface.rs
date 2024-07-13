use ash::vk;
use ash::extensions::khr::Surface;

use crate::monarch::MonarchSurface;

pub struct VulkanSurface {
    pub(crate) surface_loader: Surface,
    pub(crate) surface:        vk::SurfaceKHR,
}

impl MonarchSurface for VulkanSurface { }

impl Drop for VulkanSurface {
    fn drop(&mut self) {
        unsafe {
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}
