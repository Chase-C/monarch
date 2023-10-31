use std::error::Error;

use ash::vk;
use ash::extensions::khr::Surface;

use crate::monarch::{ MonarchSurface, SurfaceVariant };

pub struct VulkanSurface {
    pub surface_loader: Surface,
    pub surface:        vk::SurfaceKHR,
}

impl Drop for VulkanSurface {
    fn drop(&mut self) {
        unsafe {
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}

impl<'a> TryFrom<&'a MonarchSurface> for &'a VulkanSurface {
    type Error = Box<dyn Error>;

    fn try_from(surface: &'a MonarchSurface) -> Result<Self, Self::Error> {
        match &surface.0 {
            SurfaceVariant::Vulkan(surface) => {
                Ok(&surface)
            },
            //_ => Err("surface is not a Vulkan surface".into()),
        }
    }
}
