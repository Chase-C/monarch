use std::error::Error;

use raw_window_handle::{ HasRawWindowHandle, HasRawDisplayHandle };

use crate::{
    backend::{
        RendererVariant,
        MonarchDevice, DeviceVariant,
        MonarchSurface, SurfaceVariant,
        MonarchSwapchain, SwapchainVariant,
    },
    device::{ DeviceDetails, DeviceId },
    renderer::{ BackendRenderer, RendererCreateDesc, DeviceCreateDesc },
    surface::SurfaceDetails,
    swapchain::SwapchainCreateDesc,
    types::MonarchBackend,
    vulkan::renderer::VulkanRenderer,
};

pub struct Monarch {
    renderer: RendererVariant,
}

impl Monarch {
    pub fn initialize(
        backend:     MonarchBackend,
        create_desc: RendererCreateDesc,
    ) -> Result<Self, Box<dyn Error>> {
        let renderer = match backend {
            MonarchBackend::Vulkan => {
                let vulkan_renderer = VulkanRenderer::create(create_desc)?;
                RendererVariant::Vulkan(vulkan_renderer)
            },
        };

        Ok(Self {
            renderer,
        })
    }

    pub fn create_surface<W: HasRawWindowHandle + HasRawDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<MonarchSurface, Box<dyn Error>> {
        match &self.renderer {
            RendererVariant::Vulkan(vulkan_renderer) => {
                let vulkan_surface = vulkan_renderer.create_surface(window_handle)?;
                Ok(MonarchSurface(SurfaceVariant::Vulkan(vulkan_surface)))
            },
        }
    }

    pub fn enumerate_devices(
        &self,
        surface: Option<&MonarchSurface>,
    ) -> Result<Vec<DeviceDetails>, Box<dyn Error>> {
        match &self.renderer {
            RendererVariant::Vulkan(vulkan_renderer) => {
                let surface = surface.map(|surface| surface.try_into()).transpose()?;
                vulkan_renderer.enumerate_devices(surface)
            },
        }
    }

    pub fn create_device(
        &self,
        create_desc: DeviceCreateDesc,
    ) -> Result<MonarchDevice, Box<dyn Error>> {
        match &self.renderer {
            RendererVariant::Vulkan(vulkan_renderer) => {
                let vulkan_device = vulkan_renderer.create_device(create_desc)?;
                Ok(MonarchDevice(DeviceVariant::Vulkan(vulkan_device)))
            },
        }
    }

    pub fn get_surface_capabilities(
        &self,
        surface: &MonarchSurface,
        device:  &MonarchDevice,
    ) -> Result<SurfaceDetails, Box<dyn Error>> {
        match &self.renderer {
            RendererVariant::Vulkan(vulkan_renderer) => {
                let vulkan_surface = surface.try_into()?;
                let vulkan_device  = device.try_into()?;
                vulkan_renderer.get_surface_capabilities(vulkan_surface, vulkan_device)
            },
        }
    }

    pub fn create_swapchain<'a>(
        &self,
        create_desc: SwapchainCreateDesc<'a>,
    ) -> Result<MonarchSwapchain, Box<dyn Error>> {
        match &self.renderer {
            RendererVariant::Vulkan(vulkan_renderer) => {
                let create_desc = create_desc.try_into()?;
                let vulkan_swapchain = vulkan_renderer.create_swapchain(create_desc)?;
                Ok(MonarchSwapchain(SwapchainVariant::Vulkan(vulkan_swapchain)))
            },
        }
    }
}
