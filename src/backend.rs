use std::error::Error;

use crate::{
    device::BackendDevice,
    renderer::BackendRenderer,
    surface::BackendSurface,
    swapchain::BackendSwapchain,
    types::{ ImageFormat, ImageUsage, PresentMode, Extent2D, Shader, Handle, ShaderDesc }, swapchain::SwapchainCreateDesc,
};

use super::vulkan::{
    renderer::VulkanRenderer,
    device::VulkanDevice,
    surface::VulkanSurface,
    swapchain::VulkanSwapchain,
};

pub struct MonarchDevice(pub(crate) DeviceVariant);
pub struct MonarchSurface(pub(crate) SurfaceVariant);
pub struct MonarchSwapchain(pub(crate) SwapchainVariant);

impl MonarchDevice {
    pub fn create_shader(
        &self,
        shader_desc: &ShaderDesc,
    ) -> Result<Handle<Shader>, Box<dyn Error>> {
        match &self.0 {
            DeviceVariant::Vulkan(device) => device.create_shader(shader_desc),
        }
    }
}

pub(crate) trait Backend {
    type Renderer:  BackendRenderer;
    type Device:    BackendDevice;
    type Surface:   BackendSurface;
    type Swapchain: BackendSwapchain;
    type ResourceManager;

    fn into_device<'a>(
        device: &'a MonarchDevice,
    ) -> Result<&'a Self::Device, Box<dyn Error>>;

    fn into_surface(
        surface: &MonarchSurface,
    ) -> Result<&Self::Surface, Box<dyn Error>>;

    fn into_swapchain(
        swapchain: &MonarchSwapchain,
    ) -> Result<&Self::Swapchain, Box<dyn Error>>;
}

pub(crate) enum RendererVariant {
    Vulkan(VulkanRenderer),
}

pub(crate) enum DeviceVariant {
    Vulkan(VulkanDevice),
}

pub(crate) enum SurfaceVariant {
    Vulkan(VulkanSurface),
}

pub(crate) enum SwapchainVariant {
    Vulkan(VulkanSwapchain),
}

pub(crate) struct BackendSwapchainCreateDesc<'a, B: Backend> {
    pub(crate) device:        &'a B::Device,
    pub(crate) surface:       &'a B::Surface,
    pub(crate) format:        ImageFormat,
    pub(crate) usage:         ImageUsage,
    pub(crate) present_mode:  PresentMode,
    pub(crate) image_count:   u32,
    pub(crate) extent:        Extent2D,
    pub(crate) old_swapchain: Option<&'a B::Swapchain>,
}

impl<'a, B: Backend> TryFrom<SwapchainCreateDesc<'a>> for BackendSwapchainCreateDesc<'a, B> {
    type Error = Box<dyn Error>;

    fn try_from(desc: SwapchainCreateDesc<'a>) -> Result<Self, Self::Error> {
        let SwapchainCreateDesc {
            device,
            surface,
            format,
            usage,
            present_mode,
            image_count,
            extent,
            old_swapchain,
        } = desc;

        let device        = B::into_device(device)?;
        let surface       = B::into_surface(surface)?;
        let old_swapchain = old_swapchain.map(|swapchain| B::into_swapchain(swapchain)).transpose()?;

        Ok(Self {
            device,
            surface,
            format,
            usage,
            present_mode,
            image_count,
            extent,
            old_swapchain,
        })
    }
}
