use crate::types::{
    Extent2D,
    ImageFormat,
    ImageUsage,
    PresentMode,
};

pub struct SurfaceDetails {
    pub supported_formats: Vec<ImageFormat>,
    pub supported_usages:  Vec<ImageUsage>,
    pub present_modes:     Vec<PresentMode>,
    pub min_image_count:   u32,
    pub max_image_count:   u32,
    pub min_extent:        Extent2D<u32>,
    pub max_extent:        Extent2D<u32>,
    pub current_extent:    Extent2D<u32>,
}

pub trait BackendSurface {
}
