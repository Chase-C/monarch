use crate::{
    types::DispatcherList,
    Api,
};

pub mod allocate;
pub mod backend;
pub mod conversion;
pub mod device;
pub mod dispatcher;
pub mod frame;
pub mod pass_renderer;
pub mod renderer;
pub mod resource_manager;
pub mod surface;
pub mod swapchain;
pub mod types;

pub struct VulkanApi { }

impl Api for VulkanApi {
    type Renderer = renderer::VulkanRenderer;
    type Surface  = surface::VulkanSurface;

    type ResourceManager<'a> = resource_manager::VulkanResourceManager<'a>;
    type Swapchain<'a>       = swapchain::VulkanSwapchain<'a>;
    type Dispatcher<'a>      = dispatcher::VulkanDispatcher<'a>;
    type Frame<'a>           = frame::VulkanFrame<'a>;
    type PassRenderer<'a>    = pass_renderer::VulkanPassRenderer<'a>;

    type Device<'a, L: DispatcherList> = device::VulkanDevice<'a, L>;
}
