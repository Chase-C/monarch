use raw_window_handle::{ HasWindowHandle, HasDisplayHandle };
use std::error::Error;

use crate::types;

pub trait Api {
    type Renderer: Renderer<A = Self>;
    type Surface:  Surface<A = Self> + Clone;

    type ResourceManager: ResourceManager<A = Self> + Clone;
    type Swapchain:       Swapchain<A = Self> + Clone;
    type Dispatcher:      RawDispatcher<A = Self> + Clone;
    type Frame:           RawFrame<A = Self>;
    type PassRenderer:    PassRenderer<A = Self>;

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
        device_id:        types::DeviceId,
        dispatcher_descs: L,
    ) -> Result<DeviceResources<Self::A, L>, Box<dyn Error>>;

    fn create_swapchain(
        &self,
        create_desc: types::SwapchainCreateDesc<Self::A>,
    ) -> Result<<Self::A as Api>::Swapchain, Box<dyn Error>>;
}

pub struct DeviceResources<A: Api, L: types::DispatcherList> {
    pub resource_manager: A::ResourceManager,
    pub dispatchers:      L::Output<A>,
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

    fn create_semaphore(
        &mut self,
        semaphore_desc: &types::SemaphoreDesc,
    ) -> Result<types::Handle<types::Semaphore>, Box<dyn Error>>;

    fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice:  &[T],
    ) -> Result<(), Box<dyn Error>>;
}

pub trait RawDispatcher {
    type A: Api;

    fn begin_frame(
        &self,
        desc: types::BeginFrameDesc<<Self::A as Api>::Swapchain>,
    ) -> Result<<Self::A as Api>::Frame, Box<dyn Error>>;

    fn tag(&self) -> types::DispatcherTag;
}

pub trait RawFrame {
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

    fn insert_barriers(
        &self,
        barrier_descs: &[ types::BarrierDesc ],
    ) -> Result<(), Box<dyn Error>>;

    fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>>;
}

pub trait PassRenderer {
    type A: Api;

    fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), Box<dyn Error>>;
}

pub struct Dispatcher<A: Api, C> {
    pub(crate) internal:     A::Dispatcher,
    pub(crate) capabilities: std::marker::PhantomData<C>,
}

impl<A: Api, C> Dispatcher<A, C> {
    pub fn begin_frame(
        &self,
        desc: types::BeginFrameDesc<A::Swapchain>,
    ) -> Result<Frame<A, C>, Box<dyn Error>> {
        self.internal.begin_frame(desc).map(|internal| Frame { internal, capabilities: std::marker::PhantomData })
    }

    pub fn tag(&self) -> types::DispatcherTag {
        self.internal.tag()
    }
}

pub struct Frame<A: Api, C> {
    pub(crate) internal:     A::Frame,
    pub(crate) capabilities: std::marker::PhantomData<C>,
}

impl<A, C> Frame<A, C>
where A: Api {
    pub fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.submit()
    }

    pub fn insert_barriers(
        &self,
        barrier_descs: &[ types::BarrierDesc ],
    ) -> Result<(), Box<dyn Error>> {
        self.internal.insert_barriers(barrier_descs)
    }
}

impl<A, T1, T2, T3> Frame<A, (types::Graphics, T1, T2, T3)>
where A: Api {
    pub fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<A::PassRenderer, Box<dyn Error>> {
        self.internal.begin_rendering(desc)
    }

    pub fn end_rendering(
        &self,
        pass_renderer: A::PassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.end_rendering(pass_renderer)
    }
}

impl<A, T1, T2, T3> Frame<A, (T1, types::Compute, T2, T3)>
where A: Api {
}

impl<A, T1, T2, T3> Frame<A, (T1, T2, types::Transfer, T3)>
where A: Api {
    pub fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.upload_texture(upload_desc)
    }
}

impl<A, T1, T2, T3> Frame<A, (T1, T2, T3, types::Present)>
where A: Api {
    pub fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture> {
        self.internal.swapchain_image()
    }
}
