use raw_window_handle::{ HasWindowHandle, HasDisplayHandle };
use std::error::Error;

use crate::types;

pub trait MonarchRenderer {
    //type Device<'a, L: types::DispatcherList>: MonarchDevice<L>
    //    where Self: 'a;
    type Device<L: types::DispatcherList>: MonarchDevice<L>;

    type ResourceManager<'a>: MonarchResourceManager where Self: 'a;
    type Surface:             MonarchSurface;
    type Swapchain<'a>:       MonarchSwapchain where Self: 'a;

    fn create_surface<W: HasWindowHandle + HasDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<Self::Surface, Box<dyn Error>>;

    fn enumerate_devices(
        &self,
        surface: Option<&Self::Surface>,
    ) -> Result<Vec<types::DeviceDetails>, Box<dyn Error>>;

    fn create_device<'a, 's: 'a, L: types::DispatcherList>(
        &'s self,
        device_id:       types::DeviceId,
        dispatcher_list: L,
    ) -> Result<Self::Device<L>, Box<dyn Error>>;

    /*
    fn get_surface_capabilities(
        &self,
        surface: &Self::Surface,
        device:  &Self::Device,
    ) -> Result<types::SurfaceDetails, Box<dyn Error>>;
    */

    fn create_swapchain<'a, 's: 'a>(
        &'s self,
        create_desc: types::SwapchainCreateDesc<'_, Self::ResourceManager<'a>, Self::Surface, Self::Swapchain<'_>>,
    ) -> Result<Self::Swapchain<'a>, Box<dyn Error>>;
}

pub trait MonarchDevice<L: types::DispatcherList> {
    type ResourceManager<'a>: MonarchResourceManager where Self: 'a;
    type InternalDispatcher<'a>: MonarchDispatcherInternal where Self: 'a;

    fn device_resources<'a, 's: 'a>(
        &'s mut self,
    ) -> Result<(
        Self::ResourceManager<'a>,
        L::Output<'a, Self::InternalDispatcher<'a>>,
    ), Box<dyn Error>>;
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

pub struct MonarchDispatcher<'a, T, C>
where T: 'a + MonarchDispatcherInternal {
    pub(crate) internal:     T,
    pub(crate) capabilities: std::marker::PhantomData<&'a C>,
}

pub trait MonarchDispatcherInternal {
    type Swapchain<'a>: MonarchSwapchain where Self: 'a;
    type Frame<'a>: MonarchFrameInternal where Self: 'a;

    fn begin_frame<'a>(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, Self::Swapchain<'a>>,
    ) -> Result<Self::Frame<'a>, Box<dyn Error>>;
}

impl<'a, T, C> MonarchDispatcher<'a, T, C>
where T: MonarchDispatcherInternal {
    pub fn begin_frame(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, T::Swapchain<'a>>,
    ) -> Result<MonarchFrame<T::Frame<'a>, C>, Box<dyn Error>> {
        let internal = self.internal.begin_frame(desc)?;
        Ok(MonarchFrame { internal, capabilities: std::marker::PhantomData })
    }
}

pub struct MonarchFrame<'a, T: 'a, C>
where T: MonarchFrameInternal {
    pub(crate) internal:     T,
    pub(crate) capabilities: std::marker::PhantomData<&'a C>,
}

pub trait MonarchFrameInternal {
    type PassRenderer<'a>: MonarchPassRenderer where Self: 'a;

    fn begin_rendering<'a>(
        &'a self,
        desc: types::PassRendererDesc,
    ) -> Result<Self::PassRenderer<'a>, Box<dyn Error>>;

    fn end_rendering<'a>(
        &'a self,
        pass_renderer: Self::PassRenderer<'a>,
    ) -> Result<(), Box<dyn Error>>;

    fn submit(
        self,
    ) -> Result<(), Box<dyn Error>>;

    fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture>;
}

impl<'a, T, C> MonarchFrame<'a, T, C>
where T: MonarchFrameInternal {
    pub fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.submit()
    }
}

impl<'a, T, A, B, C> MonarchFrame<'a, T, (types::Graphics, A, B, C)>
where T: MonarchFrameInternal {
    pub fn begin_rendering(
        &'a self,
        desc: types::PassRendererDesc,
    ) -> Result<T::PassRenderer<'a>, Box<dyn Error>> {
        self.internal.begin_rendering(desc)
    }

    pub fn end_rendering<'b>(
        &'b self,
        pass_renderer: T::PassRenderer<'b>,
    ) -> Result<(), Box<dyn Error>> {
        self.internal.end_rendering(pass_renderer)
    }
}

impl<'a, T, A, B, C> MonarchFrame<'a, T, (A, types::Compute, B, C)>
where T: MonarchFrameInternal {
}

impl<'a, T, A, B, C> MonarchFrame<'a, T, (A, B, types::Transfer, C)>
where T: MonarchFrameInternal {
}

impl<'a, T, A, B, C> MonarchFrame<'a, T, (A, B, C, types::Present)>
where T: MonarchFrameInternal {
    pub fn swapchain_image(
        &self,
    ) -> types::Handle<types::Texture> {
        self.internal.swapchain_image()
    }
}

pub trait MonarchPassRenderer {
    fn draw(
        &self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), Box<dyn Error>>;
}
