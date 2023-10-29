use std::error::Error;

use crate::{
    backend::{
        Backend,
        MonarchDevice, DeviceVariant,
        SurfaceVariant, MonarchSurface,
        SwapchainVariant, MonarchSwapchain, MonarchFrame, FrameVariant, MonarchPassRenderer, RenderPassVariant,
    },
    vulkan::{
        renderer::VulkanRenderer,
        device::VulkanDevice,
        surface::VulkanSurface,
        swapchain::VulkanSwapchain,
    },
};

use super::{render_pass::VulkanPassRenderer, frame::VulkanFrame};

pub struct VulkanBackend;

impl Backend for VulkanBackend {
    type Renderer   = VulkanRenderer;
    type Device     = VulkanDevice;
    type Surface    = VulkanSurface;
    type Swapchain  = VulkanSwapchain;
    //type Frame      = VulkanFrame;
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

    //fn into_frame<'a>(
    //    frame: &MonarchFrame<'a>,
    //) -> Result<&'a Self::Frame, Box<dyn std::error::Error>> {
    //    frame.try_into()
    //}
}

impl<'a> TryFrom<&'a MonarchDevice> for &'a VulkanDevice {
    type Error = Box<dyn Error>;

    fn try_from(device: &'a MonarchDevice) -> Result<Self, Self::Error> {
        match &device.0 {
            DeviceVariant::Vulkan(device) => Ok(&device),
            //_ => Err("device is not a Vulkan device".into()),
        }
    }
}

impl<'a> TryFrom<&'a MonarchSurface> for &'a VulkanSurface {
    type Error = Box<dyn Error>;

    fn try_from(surface: &'a MonarchSurface) -> Result<Self, Self::Error> {
        match &surface.0 {
            SurfaceVariant::Vulkan(surface) => Ok(&surface),
            //_ => Err("surface is not a Vulkan surface".into()),
        }
    }
}

impl<'a> TryFrom<&'a MonarchSwapchain> for &'a VulkanSwapchain {
    type Error = Box<dyn Error>;

    fn try_from(swapchain: &'a MonarchSwapchain) -> Result<Self, Self::Error> {
        match &swapchain.0 {
            SwapchainVariant::Vulkan(swapchain) => Ok(&swapchain),
            //_ => Err("swapchain is not a Vulkan swapchain".into()),
        }
    }
}

impl<'a> TryFrom<&'a MonarchFrame<'a>> for &'a VulkanFrame<'a> {
    type Error = Box<dyn Error>;

    fn try_from(frame: &'a MonarchFrame<'a>) -> Result<Self, Self::Error> {
        match &frame.0 {
            FrameVariant::Vulkan(frame) => Ok(&frame),
            //_ => Err("frame is not a Vulkan frame".into()),
        }
    }
}

impl<'a> TryFrom<MonarchFrame<'a>> for VulkanFrame<'a> {
    type Error = Box<dyn Error>;

    fn try_from(frame: MonarchFrame<'a>) -> Result<Self, Self::Error> {
        match frame.0 {
            FrameVariant::Vulkan(frame) => Ok(frame),
            //_ => Err("frame is not a Vulkan frame".into()),
        }
    }
}

impl<'a> TryFrom<&'a MonarchPassRenderer<'a>> for &'a VulkanPassRenderer<'a> {
    type Error = Box<dyn Error>;

    fn try_from(render_pass: &'a MonarchPassRenderer<'a>) -> Result<Self, Self::Error> {
        match &render_pass.0 {
            RenderPassVariant::Vulkan(render_pass) => Ok(&render_pass),
            //_ => Err("render pass is not a Vulkan render pass".into()),
        }
    }
}

impl<'a> TryFrom<MonarchPassRenderer<'a>> for VulkanPassRenderer<'a> {
    type Error = Box<dyn Error>;

    fn try_from(render_pass: MonarchPassRenderer<'a>) -> Result<Self, Self::Error> {
        match render_pass.0 {
            RenderPassVariant::Vulkan(render_pass) => Ok(render_pass),
            //_ => Err("render pass is not a Vulkan render pass".into()),
        }
    }
}
