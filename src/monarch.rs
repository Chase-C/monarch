use crate::{
    device::MonarchDevice,
    renderer::{MonarchRenderer, RendererCreateDesc},
    surface::MonarchSurface,
    swapchain::MonarchSwapchain,
};

pub trait MonarchBackend {
    type Renderer:  MonarchRenderer;
    type Device:    MonarchDevice;
    type Surface:   MonarchSurface;
    type Swapchain: MonarchSwapchain;
    type ResourceManager;
}

pub fn create_renderer<B: MonarchBackend>(
    create_desc: RendererCreateDesc,
) -> Monarch<B> {
    Monarch::new(backend)
}

pub struct Monarch<B: MonarchBackend> {
    pub backend: B,
}

impl<B: MonarchBackend> Monarch<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
        }
    }

    pub fn create_renderer(&self) -> Arc<B::Renderer> {
        Arc::new(B::Renderer::new(self))
    }
}
