use crate::types::{
    primitives::{Range, Extent3D}, MemoryLocation,
    graphics::{ImageFormat, ImageUsage, BufferUsage, Filter, WrapMode, CompareOp, ImageAspect},
    handles::{Handle, Buffer, Texture},
};

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SamplerDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub mag_filter: Filter,
    pub min_filter: Filter,
    pub wrap_mode: WrapMode,
    pub compare_op: Option<CompareOp>,
    pub enable_anisotropy: bool,
}

impl Default for SamplerDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            mag_filter: Filter::Linear,
            min_filter: Filter::Linear,
            wrap_mode: WrapMode::Repeat,
            compare_op: None,
            enable_anisotropy: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub dimensions: [u32; 3],
    pub mip_levels: u32,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub sampler: Option<SamplerDesc>,
}

impl Default for TextureDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            dimensions: [0; 3],
            mip_levels: 1,
            format: ImageFormat::R8G8B8A8Unorm,
            usage: ImageUsage::Color,
            sampler: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct BufferDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub size: usize,
    pub usage: BufferUsage,
    pub location: MemoryLocation,
    //pub default_data: Option<Vec<u8>>,
}

impl Default for BufferDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            size: 0,
            usage: BufferUsage::Vertex,
            location: MemoryLocation::GpuOnly,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemaphoreDesc {
    pub debug_name: Option<String>,
    pub initial_value: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSubresourceLayers {
    pub aspect_mask: ImageAspect,
    pub mip_level: u32,
    pub layer_range: Range<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureCopyRegion {
    pub buffer_offset: u64,
    pub buffer_row_length: u32,
    pub buffer_image_height: u32,
    pub image_subresource: ImageSubresourceLayers,
    pub image_extent: Extent3D<u32>,
    pub image_offset: Extent3D<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureUploadDesc {
    pub texture: Handle<Texture>,
    pub buffer: Handle<Buffer>,
    pub regions: Vec<TextureCopyRegion>,
}