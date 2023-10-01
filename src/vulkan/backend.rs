use crate::monarch::MonarchBackend;

use super::{renderer::VulkanRenderer, device::VulkanDevice, surface::VulkanSurface, swapchain::VulkanSwapchain};

pub struct VulkanBackend;

impl MonarchBackend for VulkanBackend {
    type Renderer  = VulkanRenderer;
    type Device    = VulkanDevice;
    type Surface   = VulkanSurface;
    type Swapchain = VulkanSwapchain;
    type ResourceManager = ();
}
