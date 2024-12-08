use std::error::Error;

use crate::{
    //types::{ DispatcherList, RendererCreateDesc },
    types::RendererCreateDesc,
    Api,
};

pub mod allocate;
pub mod backend;
pub mod conversion;
//pub mod device;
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

    type ResourceManager = resource_manager::VulkanResourceManager;
    type Swapchain       = swapchain::VulkanSwapchain;
    type Dispatcher      = dispatcher::VulkanDispatcher;
    type Frame           = frame::VulkanFrame;
    type PassRenderer    = pass_renderer::VulkanPassRenderer;

    //type Device<L: DispatcherList> = device::VulkanDevice<L>;

    fn initialize(
        create_desc: RendererCreateDesc,
    ) -> Result<Self::Renderer, Box<dyn Error>> {
        renderer::VulkanRenderer::initialize(create_desc)
    }
}
