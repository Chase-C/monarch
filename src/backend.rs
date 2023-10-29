use std::error::Error;

use crate::{
    device::{BackendDevice, BeginFrameDesc},
    render_pass::{DrawDesc, PassRendererDesc},
    renderer::BackendRenderer,
    surface::BackendSurface,
    swapchain::{BackendSwapchain, SwapchainCreateDesc},
    types::{Extent2D, Handle, ImageFormat, ImageUsage, PresentMode, Shader, ShaderDesc, Texture, Semaphore},
    vulkan::{
        render_pass::VulkanPassRenderer,
        //command_buffer::{VulkanCommandBuffer, VulkanCommandPool},
        frame::VulkanFrame
    },
    //command_buffer::EndRenderingDesc,
};

use super::vulkan::{
    device::VulkanDevice, renderer::VulkanRenderer, surface::VulkanSurface,
    swapchain::VulkanSwapchain,
};

pub struct MonarchDevice(pub(crate) DeviceVariant);

pub struct MonarchSurface(pub(crate) SurfaceVariant);

pub struct MonarchSwapchain(pub(crate) SwapchainVariant);

//#[derive(Debug, Clone, Copy)]
pub struct MonarchFrame<'a, 'b>(pub(crate) FrameVariant<'a, 'b>);

pub struct MonarchPassRenderer<'a, 'b, 'c>(pub(crate) RenderPassVariant<'a, 'b, 'c>);

//pub struct MonarchCommandPool<'a>(pub(crate) CommandPoolVariant<'a>);

//pub struct MonarchCommandBuffer<'a>(pub(crate) CommandBufferVariant<'a>);

impl MonarchDevice {
    pub fn create_shader(
        &mut self,
        shader_desc: &ShaderDesc,
    ) -> Result<Handle<Shader>, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => device.create_shader(shader_desc),
        }
    }

    pub fn begin_frame<'a, 'b: 'a>(
        &'a mut self,
        desc: BeginFrameDesc<'b>,
    ) -> Result<MonarchFrame, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => {
                let frame = device.begin_frame(desc)?;
                Ok(MonarchFrame(FrameVariant::Vulkan(frame)))
            }
        }
    }

    /*
    pub fn get_command_pool(
        &mut self,
        command_pool_type: CommandPoolType,
    ) -> Result<MonarchCommandPool, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => {
                let command_pool = device.get_command_pool(command_pool_type);
                Ok(MonarchCommandPool(CommandPoolVariant::Vulkan(command_pool)))
            }
        }
    }
    */
}

/*
impl<'a> MonarchCommandPool<'a> {
    pub fn begin_recording(
        &mut self,
    ) -> Result<MonarchCommandBuffer, Box<dyn Error>> {
        match &mut self.0 {
            CommandPoolVariant::Vulkan(pool) => {
                let command_buffer = pool.begin_recording()?;
                Ok(MonarchCommandBuffer(CommandBufferVariant::Vulkan(command_buffer)))
            }
        }
    }
}

impl<'a> MonarchCommandBuffer<'a> {
    pub fn begin_rendering(
        &mut self,
        desc: PassRendererDesc,
    ) -> Result<MonarchPassRenderer, Box<dyn Error>> {
        match &mut self.0 {
            CommandBufferVariant::Vulkan(buffer) => {
                let desc = desc.try_into()?;
                let render_pass = buffer.begin_rendering(desc)?;
                Ok(MonarchPassRenderer(RenderPassVariant::Vulkan(render_pass)))
            }
        }
    }

    pub fn end_rendering(
        &mut self,
        desc: EndRenderingDesc,
    ) -> Result<(), Box<dyn Error>> {
        match &mut self.0 {
            CommandBufferVariant::Vulkan(buffer) => buffer.end_rendering(desc)
        }
    }
}
*/

impl MonarchSwapchain {
    /*
    pub fn next_frame(
        &mut self,
        command_buffer: &MonarchCommandBuffer,
    ) -> Result<MonarchFrame, Box<dyn Error>> {
        match &mut self.0 {
            SwapchainVariant::Vulkan(swapchain) => {
                let buffer = command_buffer.try_into()?;
                let frame = swapchain.next_frame(buffer)?;
                Ok(MonarchFrame(FrameVariant::Vulkan(frame)))
            }
        }
    }

    pub fn prepare_frame(
        &mut self,
        frame: &MonarchFrame,
        command_buffer: &MonarchCommandBuffer,
    ) -> Result<(), Box<dyn Error>> {
        match &mut self.0 {
            SwapchainVariant::Vulkan(swapchain) => {
                let frame: &VulkanFrame = frame.try_into()?;
                let command_buffer: &VulkanCommandBuffer = command_buffer.try_into()?;
                swapchain.prepare_frame(&frame, command_buffer)
            }
        }
    }

    pub fn present_frame(
        &self,
        frame: MonarchFrame,
    ) -> Result<(), Box<dyn Error>> {
        match &self.0 {
            SwapchainVariant::Vulkan(swapchain) => {
                let frame: VulkanFrame = frame.try_into()?;
                swapchain.present_frame(frame)
            }
        }
    }
    */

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

impl<'a, 'b> MonarchFrame<'a, 'b> {
    pub fn image_handle(&self) -> Option<Handle<Texture>> {
        match &self.0 {
            FrameVariant::Vulkan(frame) => frame.swapchain_image.map(|image| image.image_handle).into(),
        }
    }

    pub fn image_acquired_handle(&self) -> Handle<Semaphore> {
        match &self.0 {
            FrameVariant::Vulkan(frame) => frame.command_pool.sync_objects.image_acquired.into(),
        }
    }

    pub fn render_finished_handle(&self) -> Handle<Semaphore> {
        match &self.0 {
            FrameVariant::Vulkan(frame) => frame.command_pool.sync_objects.render_finished.into(),
        }
    }

    pub fn begin_rendering(
        &self,
        desc: PassRendererDesc,
    ) -> Result<MonarchPassRenderer, Box<dyn Error>> {
        match &self.0 {
            FrameVariant::Vulkan(frame) => {
                let desc = desc.try_into()?;
                let render_pass = frame.begin_rendering(desc)?;
                Ok(MonarchPassRenderer(RenderPassVariant::Vulkan(render_pass)))
            }
        }
    }

    pub fn end_rendering(
        &self,
        pass_renderer: MonarchPassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        match &self.0 {
            FrameVariant::Vulkan(frame) => {
                let pass_renderer: VulkanPassRenderer = pass_renderer.try_into()?;
                frame.end_rendering(pass_renderer)
            }
        }
    }

    pub fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        match self.0 {
            FrameVariant::Vulkan(frame) => frame.submit()
        }
    }

    pub fn test(
        &mut self,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
}

impl<'a, 'b, 'c> MonarchPassRenderer<'a, 'b, 'c> {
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

//#[derive(Debug, Clone, Copy)]
pub(crate) enum FrameVariant<'a, 'b> {
    Vulkan(VulkanFrame<'a, 'b>),
}

pub(crate) enum RenderPassVariant<'a, 'b, 'c> {
    Vulkan(VulkanPassRenderer<'a, 'b, 'c>),
}

/*
pub(crate) enum CommandPoolVariant<'a> {
    Vulkan(&'a mut VulkanCommandPool),
}

pub(crate) enum CommandBufferVariant<'a> {
    Vulkan(VulkanCommandBuffer<'a>),
}
*/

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
