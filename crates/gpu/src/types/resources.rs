use slotmap::DefaultKey;
use std::marker::PhantomData;

use crate::types::{
    primitives::{Range, Extent3D}, 
    MemoryLocation,
    rendering::{ImageFormat, ImageUsage, BufferUsage, Filter, WrapMode, CompareOp, ImageAspect},
};

// Resource handles and traits
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle<T: Resource> {
    pub(crate) key: DefaultKey,
    pub(crate) kind: PhantomData<T>,
}

impl<T: Resource> Handle<T> {
    pub fn new(key: DefaultKey) -> Self {
        Self { key, kind: PhantomData }
    }
}

impl<T: Resource> Default for Handle<T> {
    fn default() -> Self {
        Self {
            key: DefaultKey::default(),
            kind: PhantomData,
        }
    }
}

pub trait Resource {}

// Resource types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer;
impl Resource for Buffer {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture;
impl Resource for Texture {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPass;
impl Resource for RenderPass {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPassLayout;
impl Resource for RenderPassLayout {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shader;
impl Resource for Shader {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroup;
impl Resource for BindGroup {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroupLayout;
impl Resource for BindGroupLayout {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Semaphore;
impl Resource for Semaphore {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    Buffer(Handle<Buffer>),
    Texture(Handle<Texture>),
}

// Resource descriptors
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

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SemaphoreDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub initial_value: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ImageSubresourceLayers {
    pub aspect_mask: ImageAspect,
    pub mip_level: u32,
    pub layer_range: Range<u32>,
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureCopyRegion {
    pub buffer_offset: u64,
    pub buffer_row_length: u32,
    pub buffer_image_height: u32,
    pub image_subresource: ImageSubresourceLayers,
    pub image_extent: Extent3D<u32>,
    pub image_offset: Extent3D<i32>,
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureUploadDesc {
    pub texture: Handle<Texture>,
    pub buffer: Handle<Buffer>,
    #[builder(into)]
    pub regions: Vec<TextureCopyRegion>,
}

impl Default for SemaphoreDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            initial_value: 0,
        }
    }
}

impl Default for ImageSubresourceLayers {
    fn default() -> Self {
        Self {
            aspect_mask: ImageAspect::Color,
            mip_level: 0,
            layer_range: Range {
                first: 0,
                length: 1,
            },
        }
    }
}

impl Default for TextureCopyRegion {
    fn default() -> Self {
        Self {
            buffer_offset: 0,
            buffer_row_length: 0,
            buffer_image_height: 0,
            image_subresource: ImageSubresourceLayers::default(),
            image_extent: Extent3D {
                width: 0,
                height: 0,
                depth: 1,
            },
            image_offset: Extent3D {
                width: 0,
                height: 0,
                depth: 0,
            },
        }
    }
}

impl Default for TextureUploadDesc {
    fn default() -> Self {
        Self {
            texture: Handle::default(),
            buffer: Handle::default(),
            regions: Vec::new(),
        }
    }
}