use crate::{
    backend::{ MonarchDevice, MonarchSurface, MonarchSwapchain },
    types::{ ImageFormat, ImageUsage, PresentMode, Extent2D },
};

pub struct SwapchainCreateDesc<'a> {
    pub device:        &'a MonarchDevice,
    pub surface:       &'a MonarchSurface,
    pub format:        ImageFormat,
    pub usage:         ImageUsage,
    pub present_mode:  PresentMode,
    pub image_count:   u32,
    pub extent:        Extent2D<u32>,
    pub old_swapchain: Option<&'a MonarchSwapchain>,
}

pub trait BackendSwapchain { }
pub trait BackendFrame { }
