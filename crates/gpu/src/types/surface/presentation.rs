use crate::types::{primitives::Extent2D, graphics::{ImageFormat, ImageUsage}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentMode {
    Immediate,
    Mailbox,
    Fifo,
    FifoRelaxed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceDetails {
    pub present_indices: Vec<u32>,
    pub supported_formats: Vec<ImageFormat>,
    pub supported_usages: Vec<ImageUsage>,
    pub present_modes: Vec<PresentMode>,
    pub min_image_count: u32,
    pub max_image_count: u32,
    pub min_extent: Extent2D<u32>,
    pub max_extent: Extent2D<u32>,
    pub current_extent: Extent2D<u32>,
}