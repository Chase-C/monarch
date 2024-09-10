use raw_window_handle::{ HasRawWindowHandle, HasRawDisplayHandle };
use std::error::Error;

use crate::types;

pub trait MonarchRenderer {
    type Dispatcher:      MonarchDispatcherInternal;
    type ResourceManager: MonarchResourceManager;
    type Surface:         MonarchSurface;
    type Swapchain:       MonarchSwapchain;

    fn create_surface<W: HasRawWindowHandle + HasRawDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<Self::Surface, Box<dyn Error>>;

    fn enumerate_devices(
        &self,
        surface: Option<&Self::Surface>,
    ) -> Result<Vec<types::DeviceDetails>, Box<dyn Error>>;

    fn create_device<L: types::DispatcherList>(
        &self,
        device_id:       types::DeviceId,
        dispatcher_list: L,
    ) -> Result<(Self::ResourceManager, L::Output<Self::Dispatcher>), Box<dyn Error>>;

    /*
    fn get_surface_capabilities(
        &self,
        surface: &Self::Surface,
        device:  &Self::Device,
    ) -> Result<types::SurfaceDetails, Box<dyn Error>>;
    */

    fn create_swapchain<'a>(
        &self,
        create_desc: types::SwapchainCreateDesc<'a, Self::ResourceManager, Self::Surface, Self::Swapchain>,
    ) -> Result<impl MonarchSwapchain, Box<dyn Error>>;
}

pub trait MonarchSurface { }

pub trait MonarchSwapchain {
    fn image_format(&self) -> types::ImageFormat;
    fn image_usage(&self)  -> types::ImageUsage;
}

pub trait MonarchResourceManager {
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

pub trait MonarchDispatcherInternal {
    //type Frame: MonarchFrameInternal<'a>;
    type Swapchain: MonarchSwapchain;

    fn begin_frame<'a>(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, Self::Swapchain>,
    ) -> Result<impl MonarchFrameInternal + 'a, Box<dyn Error>>;
    //) -> Result<Self::Frame, Box<dyn Error>>;
}

pub trait MonarchFrameInternal {
    fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<impl MonarchPassRenderer, Box<dyn Error>>;

    fn end_rendering(
        &self,
        pass_renderer: impl MonarchPassRenderer,
    ) -> Result<(), Box<dyn Error>>;

    fn submit(
        self,
    ) -> Result<(), Box<dyn Error>>;

    fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture>;
}

pub trait MonarchPassRenderer {
    fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), Box<dyn Error>>;
}

pub struct MonarchDispatcher<T, C>
where T: MonarchDispatcherInternal {
    pub(crate) internal:     T,
    pub(crate) capabilities: std::marker::PhantomData<C>,
}

impl<T, C> MonarchDispatcher<T, C>
//where T: for<'a> MonarchDispatcherInternal<'a> {
where T: MonarchDispatcherInternal {
    pub fn begin_frame<'a>(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, T::Swapchain>,
    ) -> Result<MonarchFrame<impl MonarchFrameInternal + 'a, C>, Box<dyn Error>> {
    //) -> Result<MonarchFrame<T::Frame, C>, Box<dyn Error>> {
        let internal = self.internal.begin_frame(desc)?;
        Ok(MonarchFrame { internal, capabilities: std::marker::PhantomData })
    }
}

pub struct MonarchFrame<T, C>
where T: MonarchFrameInternal {
    pub(crate) internal:     T,
    pub(crate) capabilities: std::marker::PhantomData<C>,
}

impl<T, C> MonarchFrame<T, C>
where T: MonarchFrameInternal {
    pub fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.submit()
    }
}

impl<T, A, B, C> MonarchFrame<T, (types::Graphics, A, B, C)>
where T: MonarchFrameInternal {
    pub fn begin_rendering<'a>(
        &'a self,
        desc: types::PassRendererDesc,
    ) -> Result<impl MonarchPassRenderer + 'a, Box<dyn Error>> {
        self.internal.begin_rendering(desc)
    }

    pub fn end_rendering<P: MonarchPassRenderer>(
        &self,
        pass_renderer: P,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.end_rendering(pass_renderer)
    }
}

impl<T, A, B, C> MonarchFrame<T, (A, types::Compute, B, C)>
where T: MonarchFrameInternal {
}

impl<T, A, B, C> MonarchFrame<T, (A, B, types::Transfer, C)>
where T: MonarchFrameInternal {
}

impl<T, A, B, C> MonarchFrame<T, (A, B, C, types::Present)>
where T: MonarchFrameInternal {
    pub fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture> {
        self.internal.swapchain_image()
    }
}
