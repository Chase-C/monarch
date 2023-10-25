use std::error::Error;

use crate::{
    device::BackendDevice,
    render_pass::{DrawDesc, DrawArea, RenderPassDesc},
    renderer::BackendRenderer,
    surface::BackendSurface,
    swapchain::{BackendFrame, BackendSwapchain, SwapchainCreateDesc},
    types::{Extent2D, Handle, ImageFormat, ImageUsage, PresentMode, Shader, ShaderDesc, Texture},
    vulkan::{render_pass::VulkanRenderPass, swapchain::VulkanFrame},
};

use super::vulkan::{
    device::VulkanDevice, renderer::VulkanRenderer, surface::VulkanSurface,
    swapchain::VulkanSwapchain,
};

pub struct MonarchDevice(pub(crate) DeviceVariant);
pub struct MonarchSurface(pub(crate) SurfaceVariant);
pub struct MonarchSwapchain(pub(crate) SwapchainVariant);

#[derive(Clone, Copy)]
pub struct MonarchFrame<'a>(pub(crate) FrameVariant<'a>);
pub struct MonarchRenderPass<'a>(pub(crate) RenderPassVariant<'a>);

impl MonarchDevice {
    pub fn create_shader(
        &mut self,
        shader_desc: &ShaderDesc,
    ) -> Result<Handle<Shader>, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => device.create_shader(shader_desc),
        }
    }

    pub fn begin_render_pass<'a>(
        &mut self,
        desc: RenderPassDesc<'a>,
    ) -> Result<MonarchRenderPass<'a>, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => {
                let desc = desc.try_into()?;
                let render_pass = device.begin_render_pass(desc)?;
                Ok(MonarchRenderPass(RenderPassVariant::Vulkan(render_pass)))
            }
        }
    }

    pub fn end_render_pass(
        &mut self,
        render_pass: MonarchRenderPass,
    ) -> Result<(), Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => {
                let render_pass = match render_pass.0 {
                    RenderPassVariant::Vulkan(render_pass) => render_pass,
                };
                device.end_render_pass(render_pass)
            }
        }
    }
}

impl MonarchSwapchain {
    pub fn next_frame(&mut self) -> Result<MonarchFrame, Box<dyn Error>> {
        match &mut self.0 {
            SwapchainVariant::Vulkan(swapchain) => {
                let frame = swapchain.next_frame()?;
                Ok(MonarchFrame(FrameVariant::Vulkan(frame)))
            }
        }
    }

    pub fn present_frame<'a>(
        &mut self,
        frame: MonarchFrame<'a>,
    ) -> Result<(), Box<dyn Error>> {
        match &mut self.0 {
            SwapchainVariant::Vulkan(swapchain) => {
                let frame: VulkanFrame<'_> = frame.try_into()?;
                swapchain.present_frame(frame)
            }
        }
    }

    pub fn image_format(&self) -> ImageFormat {
        match &self.0 {
            SwapchainVariant::Vulkan(swapchain) => swapchain.image_format.into(),
        }
    }

    pub fn image_usage(&self) -> ImageUsage {
        match &self.0 {
            SwapchainVariant::Vulkan(swapchain) => swapchain.image_usage.into(),
        }
    }
}

impl<'a> MonarchFrame<'a> {
    pub fn image_handle(&self) -> Handle<Texture> {
        match &self.0 {
            FrameVariant::Vulkan(frame) => frame.swapchain_image.image_handle.into(),
        }
    }
}

impl<'a> MonarchRenderPass<'a> {
    pub fn draw(&self, draw_desc: &DrawDesc) -> Result<(), Box<dyn Error>> {
        match &self.0 {
            RenderPassVariant::Vulkan(render_pass) => render_pass.draw(draw_desc),
        }
    }
}

pub(crate) trait Backend {
    type Renderer:  BackendRenderer;
    type Device:    BackendDevice;
    type Surface:   BackendSurface;
    type Swapchain: BackendSwapchain;
    //type Frame:     BackendFrame;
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

    //fn into_frame<'a>(
    //    frame: &MonarchFrame<'a>,
    //) -> Result<&'a Self::Frame, Box<dyn Error>>;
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

#[derive(Clone, Copy)]
pub(crate) enum FrameVariant<'a> {
    Vulkan(VulkanFrame<'a>),
}

pub(crate) enum RenderPassVariant<'a> {
    Vulkan(VulkanRenderPass<'a>),
}

pub(crate) struct BackendSwapchainCreateDesc<'a, B: Backend> {
    pub(crate) device:        &'a B::Device,
    pub(crate) surface:       &'a B::Surface,
    pub(crate) format:        ImageFormat,
    pub(crate) usage:         ImageUsage,
    pub(crate) present_mode:  PresentMode,
    pub(crate) image_count:   u32,
    pub(crate) extent:        Extent2D<u32>,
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

        let device = B::into_device(device)?;
        let surface = B::into_surface(surface)?;
        let old_swapchain = old_swapchain
            .map(|swapchain| B::into_swapchain(swapchain))
            .transpose()?;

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

/*
pub(crate) struct BackendRenderPassDesc<Frame: BackendFrame> {
    pub(crate) frame:                    Frame,
    pub(crate) draw_area:                DrawArea,
    pub(crate) color_attachments:        Vec<Handle<Texture>>,
    pub(crate) depth_stencil_attachment: Option<Handle<Texture>>,
}

impl<'a, F: BackendFrame> TryFrom<RenderPassDesc<'a>> for BackendRenderPassDesc<F> {
    type Error = Box<dyn Error>;

    fn try_from(desc: RenderPassDesc<'a>) -> Result<Self, Self::Error> {
        let RenderPassDesc {
            frame,
            draw_area,
            color_attachments,
            depth_stencil_attachment,
        } = desc;

        Ok(Self {
            frame: frame.try_into()?,
            draw_area,
            color_attachments,
            depth_stencil_attachment,
        })
    }
}
*/
