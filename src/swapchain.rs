use std::sync::Arc;

use crate::{
    device::MonarchDevice,
    surface::MonarchSurface,
    types::{ ImageFormat, ImageUsage, PresentMode, Extent2D },
};

pub struct SwapchainCreateDesc<D: MonarchDevice, S: MonarchSurface, SW: MonarchSwapchain> {
    pub device:        Arc<D>,
    pub surface:       Arc<S>,
    pub format:        ImageFormat,
    pub usage:         ImageUsage,
    pub present_mode:  PresentMode,
    pub image_count:   u32,
    pub extent:        Extent2D,
    pub old_swapchain: Option<Arc<SW>>,
}

pub trait MonarchSwapchain {
}
