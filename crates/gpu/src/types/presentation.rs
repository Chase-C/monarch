use crate::{
    Api,
    gpu::Swapchain,
    types::{
        primitives::Extent2D,
        rendering::{ImageFormat, ImageUsage},
    },
};

/// Controls how frames are presented to the screen, affecting vsync behavior and performance.
///
/// Present modes determine the relationship between the application's rendering rate
/// and the display's refresh rate, impacting both latency and visual quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentMode {
    /// Present immediately without waiting for vertical blanking (no vsync).
    /// Provides lowest latency but may cause tearing.
    Immediate,
    /// Triple buffering mode - replaces older frames in the queue.
    /// Provides low latency with vsync when supported.
    Mailbox,
    /// First-in-first-out presentation with vsync (guaranteed support).
    /// Standard vsync behavior, may cause input lag but prevents tearing.
    Fifo,
    /// Relaxed FIFO that allows tearing if frames arrive late.
    /// Falls back to immediate mode when behind the refresh rate.
    FifoRelaxed,
}

/// Hardware capabilities and constraints for a rendering surface.
///
/// Contains all the information needed to create a compatible swapchain,
/// including supported formats, present modes, and size limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceDetails {
    /// Queue family indices that support presentation to this surface.
    pub present_indices: Vec<u32>,
    /// Image formats supported by this surface for swapchain creation.
    pub supported_formats: Vec<ImageFormat>,
    /// Image usage flags supported by this surface.
    pub supported_usage: ImageUsage,
    /// Present modes supported by this surface.
    pub present_modes: Vec<PresentMode>,
    /// Minimum number of images required in a swapchain for this surface.
    pub min_image_count: u32,
    /// Maximum number of images allowed in a swapchain (0 means no limit).
    pub max_image_count: u32,
    /// Minimum supported swapchain image dimensions.
    pub min_extent: Extent2D<u32>,
    /// Maximum supported swapchain image dimensions.
    pub max_extent: Extent2D<u32>,
    /// Current surface dimensions, or special values if size is determined elsewhere.
    pub current_extent: Extent2D<u32>,
}

/// Configuration for creating a new swapchain.
///
/// Defines all parameters needed to create a swapchain compatible with the target surface,
/// including format, size, and presentation behavior. Used with
/// [`Instance::create_swapchain`](crate::gpu::Instance::create_swapchain).
pub struct SwapchainCreateDesc<A: Api> {
    /// Resource manager for handling swapchain image allocation and cleanup.
    pub resource_manager: A::ResourceManager,
    /// Target surface for presentation.
    pub surface: A::Surface,
    /// Pixel format for swapchain images.
    pub format: ImageFormat,
    /// How swapchain images will be used (typically `ImageUsage::ColorAttachment`).
    pub usage: ImageUsage,
    /// Presentation mode controlling vsync and latency behavior.
    pub present_mode: PresentMode,
    /// Number of images in the swapchain (must be within surface limits).
    pub image_count: u32,
    /// Dimensions of swapchain images.
    pub extent: Extent2D<u32>,
    /// Previous swapchain to replace, enabling efficient recreation.
    pub old_swapchain: Option<A::Swapchain>,
}

impl<A: Api> SwapchainCreateDesc<A> {
    pub fn new(
        resource_manager: A::ResourceManager,
        surface: A::Surface,
    ) -> Self {
        Self {
            resource_manager,
            surface,
            format: ImageFormat::B8G8R8A8SRGB,
            usage: ImageUsage::ColorAttachment,
            present_mode: PresentMode::Fifo,
            image_count: 2,
            extent: Extent2D {
                width: 640,
                height: 480,
            },
            old_swapchain: None,
        }
    }
}

/// Optional presentation target for command-buffer creation.
///
/// The current public dispatcher API begins command buffers without a descriptor
/// and associates presentation later with
/// [`CommandBuffer::bind_swapchain`](crate::gpu::CommandBuffer::bind_swapchain).
/// This descriptor is retained for backend code that still benefits from naming
/// an optional swapchain alongside command-buffer setup.
pub struct CommandBufferDesc<T: Swapchain> {
    /// Swapchain to acquire an image from, if command-buffer creation is coupled
    /// to presentation in a backend path.
    pub swapchain: Option<T>,
}

impl<T> Default for CommandBufferDesc<T>
where
    T: Swapchain,
{
    fn default() -> Self {
        Self { swapchain: None }
    }
}
