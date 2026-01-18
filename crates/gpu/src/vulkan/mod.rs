use std::error::Error;

use crate::{
    Api,
    //types::{ DispatcherList, RendererCreateDesc },
    types::RendererCreateDesc,
};

pub mod allocate;
pub mod backend;
pub mod conversion;
pub mod descriptor_buffer;
//pub mod device;
pub mod dispatcher;
pub mod metadata;
pub mod pass_renderer;
//pub mod registry;
pub mod renderer;
pub mod resource_manager;
pub mod span;
pub mod surface;
pub mod swapchain;

pub struct VulkanApi {}

impl Api for VulkanApi {
    type Renderer = renderer::VulkanRenderer;
    type Surface = surface::VulkanSurface;

    type ResourceManager = resource_manager::VulkanResourceManager;
    type Swapchain = swapchain::VulkanSwapchain;
    type Dispatcher = dispatcher::VulkanDispatcher;
    type CommandBuffer = span::VulkanCommandBuffer;
    type PassRenderer = pass_renderer::VulkanPassRenderer;

    fn initialize(create_desc: RendererCreateDesc) -> Result<Self::Renderer, Box<dyn Error>> {
        renderer::VulkanRenderer::initialize(create_desc)
    }
}
