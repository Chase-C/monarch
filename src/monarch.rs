use std::{
    marker::PhantomData,
    error::Error,
};

use raw_window_handle::{ HasRawWindowHandle, HasRawDisplayHandle };

use crate::{
    frame::{ FrameType, FrameVariant, self },
    types,
    vulkan::{
        device::VulkanDevice,
        // frame::VulkanFrame,
        pass_renderer::VulkanPassRenderer,
        renderer::VulkanRenderer,
        surface::VulkanSurface,
        swapchain::VulkanSwapchain,
    },
};

pub enum MonarchBackend {
    Vulkan,
}

pub struct Monarch {
    renderer: RendererVariant,
}

pub struct MonarchDevice(pub(crate) DeviceVariant);
pub struct MonarchSurface(pub(crate) SurfaceVariant);
pub struct MonarchSwapchain(pub(crate) SwapchainVariant);
//pub struct MonarchFrame<'a>(pub(crate) FrameVariant<'a>);
pub struct MonarchPassRenderer<'a>(pub(crate) PassRendererVariant<'a>);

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

// pub(crate) enum FrameVariant<'a> {
//     Vulkan(VulkanFrame<'a>),
// }

pub(crate) enum PassRendererVariant<'a> {
    Vulkan(VulkanPassRenderer<'a>),
}

impl Monarch {
    pub fn initialize(
        backend:     MonarchBackend,
        create_desc: types::RendererCreateDesc,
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
    ) -> Result<Vec<types::DeviceDetails>, Box<dyn Error>> {
        match &self.renderer {
            RendererVariant::Vulkan(vulkan_renderer) => {
                let surface = surface.map(|surface| surface.try_into()).transpose()?;
                vulkan_renderer.enumerate_devices(surface)
            },
        }
    }

    pub fn create_device<const N: usize>(
        &self,
        create_desc: types::DeviceCreateDesc<N>,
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
    ) -> Result<types::SurfaceDetails, Box<dyn Error>> {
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
        create_desc: types::SwapchainCreateDesc<'a>,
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

impl MonarchDevice {
    pub fn create_bind_group_layout(
        &self,
        layout_desc: &types::BindGroupLayoutDesc,
    ) -> Result<types::Handle<types::BindGroupLayout>, Box<dyn Error>> {
        match &self.0 {
            DeviceVariant::Vulkan(device) => device.create_bind_group_layout(layout_desc),
        }
    }

    pub fn create_bind_group(
        &self,
        group_desc: &types::BindGroupDesc,
    ) -> Result<types::Handle<types::BindGroup>, Box<dyn Error>> {
        match &self.0 {
            DeviceVariant::Vulkan(device) => device.create_bind_group(group_desc),
        }
    }

    pub fn create_shader(
        &mut self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => device.create_shader(shader_desc),
        }
    }

    pub fn begin_frame<'a, T: FrameType<'a>>(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, T>,
    ) -> Result<T::Output, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => {
                let frame = device.begin_frame(desc)?;
                Ok(<T::Output as frame::private::VariantConstructable>::from_variant(
                    frame::private::VariantHolder(FrameVariant::Vulkan(frame))
                ))
            }
        }
    }

    pub fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => device.create_buffer(buffer_desc),
        }
    }

    pub fn create_texture(
        &mut self,
        texture_desc: &types::TextureDesc,
    ) -> Result<types::Handle<types::Texture>, Box<dyn Error>> {
        match &mut self.0 {
            DeviceVariant::Vulkan(device) => device.create_texture(texture_desc),
        }
    }

    pub fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice:  &[T],
    ) -> Result<(), Box<dyn Error>> {
        match &self.0 {
            DeviceVariant::Vulkan(device) => device.copy_slice_to_buffer(buffer, slice),
        }
    }
}

impl MonarchSwapchain {
    pub fn image_format(&self) -> types::ImageFormat {
        match &self.0 {
            SwapchainVariant::Vulkan(swapchain) => swapchain.image_format.into(),
        }
    }

    pub fn image_usage(&self) -> types::ImageUsage {
        match &self.0 {
            SwapchainVariant::Vulkan(swapchain) => swapchain.image_usage.into(),
        }
    }
}

// impl<'a> MonarchFrame<'a> {
//     pub fn swapchain_image_handle(&self) -> Option<types::Handle<types::Texture>> {
//         match &self.0 {
//             FrameVariant::Vulkan(frame) => frame.swapchain.as_ref().map(|frame| frame.swapchain_image.image_handle).into(),
//         }
//     }
//
//     pub fn image_acquired_handle(&self) -> types::Handle<types::Semaphore> {
//         match &self.0 {
//             FrameVariant::Vulkan(frame) => frame.command_pool.sync_objects.image_acquired.into(),
//         }
//     }
//
//     pub fn render_finished_handle(&self) -> types::Handle<types::Semaphore> {
//         match &self.0 {
//             FrameVariant::Vulkan(frame) => frame.command_pool.sync_objects.render_finished.into(),
//         }
//     }
//
//     pub fn begin_rendering(
//         &self,
//         desc: types::PassRendererDesc,
//     ) -> Result<MonarchPassRenderer, Box<dyn Error>> {
//         match &self.0 {
//             FrameVariant::Vulkan(frame) => {
//                 let desc = desc.try_into()?;
//                 let render_pass = frame.begin_rendering(desc)?;
//                 Ok(MonarchPassRenderer(PassRendererVariant::Vulkan(render_pass)))
//             }
//         }
//     }
//
//     pub fn end_rendering(
//         &self,
//         pass_renderer: MonarchPassRenderer,
//     ) -> Result<(), Box<dyn Error>> {
//         match &self.0 {
//             FrameVariant::Vulkan(frame) => {
//                 let pass_renderer: VulkanPassRenderer = pass_renderer.try_into()?;
//                 frame.end_rendering(pass_renderer)
//             }
//         }
//     }
//
//     pub fn submit(
//         self,
//     ) -> Result<(), Box<dyn Error>> {
//         match self.0 {
//             FrameVariant::Vulkan(frame) => frame.submit(),
//         }
//     }
// }

impl<'a> MonarchPassRenderer<'a> {
    pub fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        match &self.0 {
            PassRendererVariant::Vulkan(render_pass) => render_pass.draw(draw_desc),
        }
    }
}
