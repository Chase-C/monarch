use std::error::Error;

use crate::{
    backend::{
        Backend,
        MonarchDevice, DeviceVariant,
        SurfaceVariant, MonarchSurface,
        SwapchainVariant, MonarchSwapchain,
    },
    vulkan::{
        renderer::VulkanRenderer,
        device::VulkanDevice,
        surface::VulkanSurface,
        swapchain::VulkanSwapchain,
    },
};

pub struct VulkanBackend;

impl Backend for VulkanBackend {
    type Renderer  = VulkanRenderer;
    type Device    = VulkanDevice;
    type Surface   = VulkanSurface;
    type Swapchain = VulkanSwapchain;
    type ResourceManager = ();

    fn into_device(
        device: &MonarchDevice,
    ) -> Result<&Self::Device, Box<dyn std::error::Error>> {
        device.try_into()
    }

    fn into_surface(
        surface: &MonarchSurface,
    ) -> Result<&Self::Surface, Box<dyn std::error::Error>> {
        surface.try_into()
    }

    fn into_swapchain(
        swapchain: &MonarchSwapchain,
    ) -> Result<&Self::Swapchain, Box<dyn std::error::Error>> {
        swapchain.try_into()
    }
}

impl TryFrom<&MonarchDevice> for &VulkanDevice {
    type Error = Box<dyn Error>;

    fn try_from(device: &MonarchDevice) -> Result<Self, Self::Error> {
        match device.0 {
            DeviceVariant::Vulkan(device) => Ok(&device),
            _ => Err("device is not a Vulkan device".into()),
        }
    }
}

impl TryFrom<&MonarchSurface> for &VulkanSurface {
    type Error = Box<dyn Error>;

    fn try_from(surface: &MonarchSurface) -> Result<Self, Self::Error> {
        match surface.0 {
            SurfaceVariant::Vulkan(surface) => Ok(&surface),
            _ => Err("surface is not a Vulkan surface".into()),
        }
    }
}

impl TryFrom<&MonarchSwapchain> for &VulkanSwapchain {
    type Error = Box<dyn Error>;

    fn try_from(swapchain: &MonarchSwapchain) -> Result<Self, Self::Error> {
        match swapchain.0 {
            SwapchainVariant::Vulkan(swapchain) => Ok(&swapchain),
            _ => Err("swapchain is not a Vulkan swapchain".into()),
        }
    }
}
