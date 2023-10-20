use crate::types::{
    Extent2D,
    ImageFormat,
    ImageUsage,
    PresentMode,
};

pub struct SurfaceDetails {
    supported_formats: Vec<ImageFormat>,
    supported_usages:  Vec<ImageUsage>,
    present_modes:     Vec<PresentMode>,
    min_image_count:   u32,
    max_image_count:   u32,
    min_extent:        Extent2D<u32>,
    max_extent:        Extent2D<u32>,
    current_extent:    Extent2D<u32>,
}

pub trait BackendSurface {
}
