use crate::{
    device::MonarchDevice,
    renderer::MonarchRenderer,
};

pub trait MonarchBackend {
    type Renderer: MonarchRenderer;
    type Device:   MonarchDevice;
    type Surface;
    type Swapchain;
    type ResourceManager;
}

pub struct Monarch<B: MonarchBackend> {
    backend: B,
}

impl<B: MonarchBackend> Monarch<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
        }
    }
}
