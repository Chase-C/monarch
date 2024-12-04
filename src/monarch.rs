use raw_window_handle::{ HasWindowHandle, HasDisplayHandle };
use std::error::Error;

use crate::types;

pub trait Api {
    type Renderer: Renderer<A = Self>;
    type Surface:  Surface<A = Self> + Clone;

    type ResourceManager: ResourceManager<A = Self> + Clone;
    type Swapchain:       Swapchain<A = Self> + Clone;
    type Dispatcher:      DispatcherInternal<A = Self>;
    type Frame:           FrameInternal<A = Self>;
    type PassRenderer:    PassRenderer<A = Self>;

    type Device<L: types::DispatcherList>: Device<L, A = Self>;

    fn initialize(
        create_desc: types::RendererCreateDesc,
    ) -> Result<Self::Renderer, Box<dyn Error>>;
}

pub trait Renderer {
    type A: Api;

    fn create_surface<W: HasWindowHandle + HasDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<<Self::A as Api>::Surface, Box<dyn Error>>;

    fn enumerate_devices(
        &self,
        surface: Option<&<Self::A as Api>::Surface>,
    ) -> Result<Vec<types::DeviceDetails>, Box<dyn Error>>;

    fn create_device<L: types::DispatcherList>(
        &self,
        device_id:   types::DeviceId,
        dispatchers: L,
    ) -> Result<<Self::A as Api>::Device<L>, Box<dyn Error>>;

    /*
    fn get_surface_capabilities(
        &self,
        surface: &Self::Surface,
        device:  &Self::Device,
    ) -> Result<types::SurfaceDetails, Box<dyn Error>>;
    */

    fn create_swapchain(
        &self,
        create_desc: types::SwapchainCreateDesc<Self::A>,
    ) -> Result<<Self::A as Api>::Swapchain, Box<dyn Error>>;
}

pub trait Device<L: types::DispatcherList> {
    type A: Api;

    fn device_resources(
        &mut self,
    ) -> Result<(
        <Self::A as Api>::ResourceManager,
        L::Output<<Self::A as Api>::Dispatcher>,
    ), Box<dyn Error>>;
}

pub trait Surface {
    type A: Api;
}

pub trait Swapchain {
    type A: Api;

    fn image_format(&self) -> types::ImageFormat;
    fn image_usage(&self)  -> types::ImageUsage;
}

pub trait ResourceManager {
    type A: Api;

    fn create_bind_group_layout(
        &self,
        layout_desc: &types::BindGroupLayoutDesc,
    ) -> Result<types::Handle<types::BindGroupLayout>, Box<dyn Error>>;

    fn create_bind_group(
        &self,
        group_desc: &types::BindGroupDesc,
    ) -> Result<types::Handle<types::BindGroup>, Box<dyn Error>>;

    fn create_shader(
        &mut self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>>;

    fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, Box<dyn Error>>;

    fn create_texture(
        &mut self,
        texture_desc: &types::TextureDesc,
    ) -> Result<types::Handle<types::Texture>, Box<dyn Error>>;

    fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice:  &[T],
    ) -> Result<(), Box<dyn Error>>;
}

pub struct Dispatcher<T, C>
where T: DispatcherInternal {
    pub(crate) internal:     T,
    pub(crate) capabilities: std::marker::PhantomData<C>,
}

pub trait DispatcherInternal {
    type A: Api;

    fn begin_frame(
        &self,
        desc: types::BeginFrameDesc<<Self::A as Api>::Swapchain>,
    ) -> Result<<Self::A as Api>::Frame, Box<dyn Error>>;
}

impl<T, C> Dispatcher<T, C>
where T: DispatcherInternal {
    pub fn begin_frame(
        &self,
        desc: types::BeginFrameDesc<<T::A as Api>::Swapchain>,
    ) -> Result<Frame<<T::A as Api>::Frame, C>, Box<dyn Error>> {
        let internal = self.internal.begin_frame(desc)?;
        Ok(Frame { internal, capabilities: std::marker::PhantomData })
    }
}

pub struct Frame<T, C>
where T: FrameInternal {
    pub(crate) internal:     T,
    pub(crate) capabilities: std::marker::PhantomData<C>,
}

pub trait FrameInternal {
    type A: Api;

    fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<<Self::A as Api>::PassRenderer, Box<dyn Error>>;

    fn end_rendering(
        &self,
        pass_renderer: <Self::A as Api>::PassRenderer,
    ) -> Result<(), Box<dyn Error>>;

    fn submit(
        self,
    ) -> Result<(), Box<dyn Error>>;

    fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture>;
}

impl<T, C> Frame<T, C>
where T: FrameInternal {
    pub fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.submit()
    }
}

impl<T, A, B, C> Frame<T, (types::Graphics, A, B, C)>
where T: FrameInternal {
    pub fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<<T::A as Api>::PassRenderer, Box<dyn Error>> {
        self.internal.begin_rendering(desc)
    }

    pub fn end_rendering(
        &self,
        pass_renderer: <T::A as Api>::PassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.end_rendering(pass_renderer)
    }
}

impl<T, A, B, C> Frame<T, (A, types::Compute, B, C)>
where T: FrameInternal {
}

impl<T, A, B, C> Frame<T, (A, B, types::Transfer, C)>
where T: FrameInternal {
}

impl<T, A, B, C> Frame<T, (A, B, C, types::Present)>
where T: FrameInternal {
    pub fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture> {
        self.internal.swapchain_image()
    }
}

pub trait PassRenderer {
    type A: Api;

    fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), Box<dyn Error>>;
}
