use crate::{types::CommandPoolType, backend::MonarchSwapchain};

pub type DeviceId = u32;
pub type VendorId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceType {
    Unknown,
    Discrete,
    Integrated,
    Virtual,
    CPU,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceDetails {
    pub device_name: String,
    pub device_type: DeviceType,
    pub device_id:   DeviceId,
    pub vendor_id:   VendorId,

    pub supports_surface: Option<bool>,

    pub supports_graphics:       bool,
    pub supports_compute:        bool,
    pub supports_transfer:       bool,
    pub supports_sparse_binding: bool,

    pub multi_viewport:      bool,
    pub tessellation_shader: bool,
    pub geometry_shader:     bool,
}

pub struct BeginFrameDesc<'a> {
    pub pool_type: CommandPoolType,
    pub swapchain: Option<&'a MonarchSwapchain>,
}

pub trait BackendDevice {
}
