use crate::{
    Api,
    monarch::Swapchain,
    types::{primitives::Extent2D, graphics::ImageFormat, graphics::ImageUsage, surface::PresentMode},
};

pub struct SwapchainCreateDesc<A: Api> {
    pub resource_manager: A::ResourceManager,
    pub surface: A::Surface,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub present_mode: PresentMode,
    pub image_count: u32,
    pub extent: Extent2D<u32>,
    pub old_swapchain: Option<A::Swapchain>,
}

pub struct BeginFrameDesc<T: Swapchain> {
    pub swapchain: Option<T>,
}

impl<T> Default for BeginFrameDesc<T>
where
    T: Swapchain,
{
    fn default() -> Self {
        Self { swapchain: None }
    }
}