use slotmap::DefaultKey;
use std::marker::PhantomData;

use crate::types::{
    primitives::{Range, Extent3D}, 
    MemoryLocation,
    rendering::{ImageFormat, ImageUsage, BufferUsage, Filter, WrapMode, CompareOp, ImageAspect},
};

/// Strongly-typed handle for GPU resources
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle<T: Resource> {
    /// Internal slot map key for resource lookup
    pub(crate) key: DefaultKey,
    /// Phantom data to enforce type safety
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

/// Marker trait for GPU resources that can be referenced by handles
pub trait Resource {}

/// GPU buffer resource marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer;
impl Resource for Buffer {}

/// GPU texture/image resource marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture;
impl Resource for Texture {}

/// Render pass resource marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPass;
impl Resource for RenderPass {}

/// Render pass layout resource marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPassLayout;
impl Resource for RenderPassLayout {}

/// Compiled shader program resource marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shader;
impl Resource for Shader {}

/// Resource binding group marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroup;
impl Resource for BindGroup {}

/// Binding group layout template marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroupLayout;
impl Resource for BindGroupLayout {}

/// GPU synchronization semaphore marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Semaphore;
impl Resource for Semaphore {}

/// Union type for GPU resources that require memory allocation
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    Buffer(Handle<Buffer>),
    Texture(Handle<Texture>),
}

/// Configuration for texture sampling behavior
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SamplerDesc {
    /// Optional debug name for identification
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Magnification filter mode
    pub mag_filter: Filter,
    /// Minification filter mode
    pub min_filter: Filter,
    /// Texture coordinate wrapping behavior
    pub wrap_mode: WrapMode,
    /// Optional depth comparison operation
    pub compare_op: Option<CompareOp>,
    /// Whether to enable anisotropic filtering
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

/// Configuration for creating GPU textures
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureDesc {
    /// Optional debug name for identification
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Texture dimensions [width, height, depth] - use depth=1 for 2D textures
    pub dimensions: [u32; 3],
    /// Number of mipmap levels
    pub mip_levels: u32,
    /// Pixel format of the texture
    pub format: ImageFormat,
    /// Intended usage patterns for the texture
    pub usage: ImageUsage,
    /// Optional sampler configuration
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

/// Configuration for creating GPU buffers
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct BufferDesc {
    /// Optional debug name for identification
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Size of the buffer in bytes
    pub size: usize,
    /// Intended usage patterns for the buffer
    pub usage: BufferUsage,
    /// Memory allocation strategy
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

/// Configuration for creating GPU synchronization semaphores
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SemaphoreDesc {
    /// Optional debug name for identification
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Initial value for timeline semaphores
    pub initial_value: u64,
}

/// Specification for texture subresource layers
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ImageSubresourceLayers {
    /// Which aspect of the image to access (color, depth, stencil)
    pub aspect_mask: ImageAspect,
    /// Mipmap level to access
    pub mip_level: u32,
    /// Range of array layers to access
    pub layer_range: Range<u32>,
}

/// Region specification for texture copy operations
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureCopyRegion {
    /// Byte offset in the source/destination buffer
    pub buffer_offset: u64,
    /// Row length in pixels (0 means tightly packed)
    pub buffer_row_length: u32,
    /// Image height in pixels (0 means tightly packed)
    pub buffer_image_height: u32,
    /// Which texture subresource to copy
    pub image_subresource: ImageSubresourceLayers,
    /// Size of the region to copy
    pub image_extent: Extent3D<u32>,
    /// Offset within the texture to start copying
    pub image_offset: Extent3D<i32>,
}

/// Configuration for uploading data to a texture
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureUploadDesc {
    /// Target texture to upload to
    pub texture: Handle<Texture>,
    /// Source buffer containing the texture data
    pub buffer: Handle<Buffer>,
    /// Regions to copy from buffer to texture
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