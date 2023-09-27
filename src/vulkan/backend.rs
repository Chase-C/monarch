use crate::monarch::MonarchBackend;

use super::renderer::VulkanRenderer;

pub struct VulkanBackend;

impl MonarchBackend for VulkanBackend {
    type Renderer = VulkanRenderer;
    type Device = ();
    type Surface = ();
    type Swapchain = ();
    type ResourceManager = ();
}
