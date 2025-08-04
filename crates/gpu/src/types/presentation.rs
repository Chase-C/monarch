use crate::{
    Api,
    monarch::Swapchain,
    types::{primitives::Extent2D, rendering::{ImageFormat, ImageUsage}},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentMode {
    Immediate,
    Mailbox,
    Fifo,
    FifoRelaxed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceDetails {
    pub present_indices: Vec<u32>,
    pub supported_formats: Vec<ImageFormat>,
    pub supported_usages: Vec<ImageUsage>,
    pub present_modes: Vec<PresentMode>,
    pub min_image_count: u32,
    pub max_image_count: u32,
    pub min_extent: Extent2D<u32>,
    pub max_extent: Extent2D<u32>,
    pub current_extent: Extent2D<u32>,
}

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

#[derive(monarch_builder_macro::ChainableBuilder)]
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