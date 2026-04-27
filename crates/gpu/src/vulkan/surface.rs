use std::sync::Arc;

use ash::khr::surface;
use ash::vk;
use log::debug;

use super::{VulkanApi, instance::InstanceShared};
use crate::gpu::Surface;

#[derive(Clone)]
pub struct VulkanSurface {
    pub(crate) shared: Arc<SurfaceShared>,
}

pub(crate) struct SurfaceShared {
    pub(crate) _renderer: Arc<InstanceShared>,
    pub(crate) surface_loader: surface::Instance,
    pub(crate) surface: vk::SurfaceKHR,
}

impl Surface for VulkanSurface {
    type A = VulkanApi;
}

impl Drop for SurfaceShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan surface");
        unsafe {
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}
