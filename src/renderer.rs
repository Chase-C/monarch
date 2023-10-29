use std::error::Error;
use raw_window_handle::{
    RawDisplayHandle,
    HasRawDisplayHandle,
    HasRawWindowHandle,
};

use crate::{
    backend::{ Backend, BackendSwapchainCreateDesc },
    device::{ DeviceDetails, DeviceId, BackendDevice },
    surface::{ BackendSurface, SurfaceDetails },
    swapchain::BackendSwapchain,
};

pub struct RendererCreateDesc<'a> {
    pub application_name:    &'a str,
    pub application_version: u32,
    pub raw_display_handle:  Option<RawDisplayHandle>,
    pub enable_validation:   bool,
}

pub struct DeviceCreateDesc {
    pub device_id:      DeviceId,
    pub graphics_pools: u32,
    pub compute_pools:  u32,
    pub transfer_pools: u32,
}

pub(crate) trait BackendRenderer {
    type Backend:   Backend;
    type Device:    BackendDevice;
    type Surface:   BackendSurface;
    type Swapchain: BackendSwapchain;

    fn create_surface<W: HasRawWindowHandle + HasRawDisplayHandle>(
        &self,
            window_handle: &W,
        ) -> Result<Self::Surface, Box<dyn Error>>;

    fn enumerate_devices(
        &self,
        surface: Option<&Self::Surface>,
    ) -> Result<Vec<DeviceDetails>, Box<dyn Error>>;

    fn create_device(
        &self,
        create_desc: DeviceCreateDesc,
    ) -> Result<Self::Device, Box<dyn Error>>;

    fn get_surface_capabilities(
        &self,
        surface: &Self::Surface,
        device:  &Self::Device,
    ) -> Result<SurfaceDetails, Box<dyn Error>>;

    fn create_swapchain<'a>(
        &self,
        create_desc: BackendSwapchainCreateDesc<'a, Self::Backend>,
    ) -> Result<Self::Swapchain, Box<dyn Error>>;
}
