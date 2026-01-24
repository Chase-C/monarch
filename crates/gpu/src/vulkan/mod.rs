use std::error::Error;

use crate::{
    Api,
    //types::{ DispatcherList, RendererCreateDesc },
    types::RendererCreateDesc,
};

pub mod allocate;
pub mod command_buffer;
pub mod conversion;
pub mod descriptor_buffer;
//pub mod device;
pub mod dispatcher;
pub mod instance;
pub mod metadata;
pub mod pass_renderer;
//pub mod registry;
pub mod resource_manager;
pub mod surface;
pub mod swapchain;

pub struct VulkanApi {}

impl Api for VulkanApi {
    type Instance = instance::VulkanInstance;
    type Surface = surface::VulkanSurface;

    type ResourceManager = resource_manager::VulkanResourceManager;
    type Swapchain = swapchain::VulkanSwapchain;
    type Dispatcher = dispatcher::VulkanDispatcher;
    type CommandBuffer = command_buffer::VulkanCommandBuffer;
    type PassRenderer = pass_renderer::VulkanPassRenderer;

    fn initialize(create_desc: RendererCreateDesc) -> Result<Self::Instance, Box<dyn Error>> {
        instance::VulkanInstance::initialize(create_desc)
    }
}
