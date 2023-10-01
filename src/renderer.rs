use std::{ error::Error, sync::Arc };
use raw_window_handle::{
    RawDisplayHandle,
    HasRawDisplayHandle,
    HasRawWindowHandle,
};

use crate::{
    device::{ DeviceDetails, DeviceId, MonarchDevice },
    surface::{ MonarchSurface, SurfaceDetails },
    swapchain::{ MonarchSwapchain, SwapchainCreateDesc },
};

pub struct RendererCreateDesc<'a> {
    pub application_name:    &'a str,
    pub application_version: u32,
    pub raw_display_handle:  Option<RawDisplayHandle>,
    pub enable_validation:   bool,
}

pub trait MonarchRenderer {
    type Device:    MonarchDevice;
    type Surface:   MonarchSurface;
    type Swapchain: MonarchSwapchain;

    fn create_surface<W: HasRawWindowHandle + HasRawDisplayHandle>(
        self:          &Arc<Self>,
        window_handle: &W,
    ) -> Result<Arc<Self::Surface>, Box<dyn Error>>;

    fn enumerate_devices(
        self:    &Arc<Self>,
        surface: Option<&Self::Surface>,
    ) -> Result<Vec<DeviceDetails>, Box<dyn Error>>;

    fn create_device(
        self:      &Arc<Self>,
        device_id: DeviceId,
    ) -> Result<Arc<Self::Device>, Box<dyn Error>>;

    fn get_surface_capabilities(
        self:    &Arc<Self>,
        surface: &Self::Surface,
        device:  &Self::Device,
    ) -> Result<SurfaceDetails, Box<dyn Error>>;

    fn create_swapchain(
        self:        &Arc<Self>,
        create_desc: SwapchainCreateDesc<Self::Device, Self::Surface, Self::Swapchain>,
    ) -> Result<Arc<Self::Swapchain>, Box<dyn Error>>;
}
