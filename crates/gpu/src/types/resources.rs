use std::marker::PhantomData;

use crate::types::{
    primitives::{Range, Extent3D},
    MemoryLocation,
    rendering::{ImageFormat, ImageUsage, BufferUsage, Filter, WrapMode, CompareOp, ImageAspect},
};

/// Strongly-typed handle for GPU resources providing zero-cost access.
///
/// Handles store backend-specific data directly, eliminating indirection.
/// Size varies by resource type for optimal memory usage.
#[repr(transparent)]
pub struct Handle<T: Resource> {
    /// Resource-specific handle data (size varies by type)
    data: T::HandleData,
    /// Phantom data to enforce type safety
    _phantom: PhantomData<T>,
}

impl<T: Resource> Handle<T> {
    #[inline(always)]
    pub fn new(data: T::HandleData) -> Self {
        Self {
            data,
            _phantom: PhantomData,
        }
    }

    #[inline(always)]
    pub fn data(&self) -> T::HandleData {
        self.data
    }
}

// Derive standard traits
impl<T: Resource> Copy for Handle<T> {}

impl<T: Resource> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Resource> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handle")
            .field("type", &std::any::type_name::<T>())
            .finish()
    }
}

impl<T: Resource> std::hash::Hash for Handle<T>
where
    T::HandleData: std::hash::Hash,
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.data.hash(state);
    }
}

impl<T: Resource> PartialEq for Handle<T>
where
    T::HandleData: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}

impl<T: Resource> Eq for Handle<T>
where
    T::HandleData: Eq,
{}

impl<T: Resource> Default for Handle<T>
where
    T::HandleData: Default,
{
    fn default() -> Self {
        Self {
            data: T::HandleData::default(),
            _phantom: PhantomData,
        }
    }
}

/// Marker trait for GPU resources that can be referenced by handles
pub trait Resource {
    /// Backend-specific handle data stored directly in Handle<T>
    type HandleData: Copy + Send + Sync + 'static;
}

/// Marker trait for bindless resources that use generational indices.
/// These resources have HandleData = u32 with packed index + generation.
pub trait BindlessResource: Resource<HandleData = u32> {
    /// Number of bits used for the index (default: 20 = 1M resources)
    const INDEX_BITS: u32 = 20;
    /// Number of bits used for generation (default: 12 = 4096 generations)
    const GEN_BITS: u32 = 12;
    /// Mask for extracting the index
    const INDEX_MASK: u32 = (1 << Self::INDEX_BITS) - 1;
    /// Mask for extracting the generation (after shifting)
    const GEN_MASK: u32 = (1 << Self::GEN_BITS) - 1;
}

impl BindlessResource for Buffer {}
impl BindlessResource for Texture {}

impl<T: BindlessResource> Handle<T> {
    /// Extract the index portion of a bindless handle
    #[inline(always)]
    pub fn index(&self) -> u32 {
        self.data & T::INDEX_MASK
    }

    /// Extract the generation portion of a bindless handle
    #[inline(always)]
    pub fn generation(&self) -> u32 {
        (self.data >> T::INDEX_BITS) & T::GEN_MASK
    }

    /// Create a bindless handle from index and generation parts
    #[inline(always)]
    pub fn from_parts(index: u32, generation: u32) -> Self {
        debug_assert!(index <= T::INDEX_MASK, "Index exceeds maximum bindless slots");
        debug_assert!(generation <= T::GEN_MASK, "Generation exceeds maximum");
        Self::new((generation << T::INDEX_BITS) | (index & T::INDEX_MASK))
    }

    /// Returns a null/invalid handle (index 0, generation 0)
    #[inline(always)]
    pub fn null() -> Self {
        Self::new(0)
    }

    /// Check if this is a null handle
    #[inline(always)]
    pub fn is_null(&self) -> bool {
        self.data == 0
    }
}

/// Marker type for GPU buffer resources (vertex data, uniforms, staging, etc.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer;

// Bindless resources use packed u32 (20-bit index + 12-bit generation)
impl Resource for Buffer {
    type HandleData = u32;  // Generational index for bindless access
}

/// Marker type for GPU synchronization semaphores used for timeline synchronization
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Semaphore;

impl Resource for Semaphore {
    type HandleData = u64;  // vk::Semaphore
}

/// Marker type for binding group layout templates defining resource binding signatures
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroupLayout;

impl Resource for BindGroupLayout {
    type HandleData = u64;  // vk::DescriptorSetLayout
}

/// Marker type for GPU texture/image resources (2D/3D textures, render targets, depth buffers)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture;

// Bindless resources use packed u32 (20-bit index + 12-bit generation)
impl Resource for Texture {
    type HandleData = u32;  // Generational index for bindless access
}

/// Marker type for resource binding groups containing textures, buffers, and samplers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroup;

impl Resource for BindGroup {
    type HandleData = [u64; 2];  // [descriptor_set, descriptor_pool]
}

/// Marker type for compiled shader programs (graphics or compute pipelines)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shader;

impl Resource for Shader {
    type HandleData = [u64; 2];  // [pipeline, pipeline_layout]
}

/// Marker type for render pass instances defining a complete rendering operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPass;

impl Resource for RenderPass {
    type HandleData = u64;  // Placeholder for now
}

/// Marker type for render pass layouts defining attachment formats and load/store operations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPassLayout;

impl Resource for RenderPassLayout {
    type HandleData = u64;  // Placeholder for now
}

/// Union type for GPU resources that require dedicated memory allocation.
///
/// Used internally by the resource manager to track memory-backed resources
/// for cleanup and memory management operations.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    Buffer(Handle<Buffer>),
    Texture(Handle<Texture>),
}

/// Configuration for texture sampling behavior.
///
/// Defines how the GPU samples textures during rendering, including filtering,
/// coordinate wrapping, and optional depth comparison for shadow mapping.
/// Uses chainable builder pattern for ergonomic configuration.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SamplerDesc {
    /// Optional debug name for identification in debugging tools
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Magnification filter when texture is larger than rendered size
    pub mag_filter: Filter,
    /// Minification filter when texture is smaller than rendered size
    pub min_filter: Filter,
    /// Texture coordinate wrapping behavior (repeat, clamp, mirror)
    pub wrap_mode: WrapMode,
    /// Optional depth comparison operation for shadow mapping
    pub compare_op: Option<CompareOp>,
    /// Whether to enable anisotropic filtering for improved quality at oblique angles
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

/// Configuration for creating GPU textures.
///
/// Defines all properties needed to allocate GPU texture memory and create
/// the underlying image resource. Supports 2D and 3D textures with mipmapping.
/// Uses chainable builder pattern for ergonomic configuration.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureDesc {
    /// Optional debug name for identification in debugging tools
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Texture dimensions [width, height, depth] - use depth=1 for 2D textures
    pub dimensions: [u32; 3],
    /// Number of mipmap levels (1 = no mipmapping)
    pub mip_levels: u32,
    /// Pixel format (RGBA8, depth formats, etc.)
    pub format: ImageFormat,
    /// Intended usage patterns (sampled, render target, transfer operations)
    pub usage: ImageUsage,
    /// Optional sampler configuration attached to this texture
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

/// Configuration for creating GPU buffers.
///
/// Defines all properties needed to allocate GPU buffer memory including size,
/// usage patterns, and memory location strategy. Supports vertex data, uniforms,
/// staging buffers, and compute storage. Uses chainable builder pattern.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct BufferDesc {
    /// Optional debug name for identification in debugging tools
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Size of the buffer in bytes
    pub size: usize,
    /// Intended usage patterns (vertex, uniform, storage, transfer operations)
    pub usage: BufferUsage,
    /// Memory allocation strategy (GPU-only, CPU-visible, etc.)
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

/// Configuration for creating GPU synchronization semaphores.
///
/// Timeline semaphores provide fine-grained synchronization between GPU operations
/// and CPU-GPU coordination with incrementing counter values.
#[derive(Debug, Clone, PartialEq, Default, monarch_builder_macro::ChainableBuilder)]
pub struct SemaphoreDesc {
    /// Optional debug name for identification in debugging tools
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Initial timeline value (typically 0)
    pub initial_value: u64,
}

/// Specification for texture subresource layers in copy operations.
///
/// Defines which part of a texture to access during transfer operations,
/// including specific mipmap levels and array layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct ImageSubresourceLayers {
    /// Which aspect of the image to access (color, depth, stencil)
    pub aspect_mask: ImageAspect,
    /// Specific mipmap level to access (0 = highest resolution)
    pub mip_level: u32,
    /// Range of array layers for texture arrays (typically first=0, length=1)
    pub layer_range: Range<u32>,
}

/// Region specification for buffer-to-texture copy operations.
///
/// Defines a rectangular region within a texture and corresponding buffer layout
/// for efficient data transfer operations like texture uploads.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureCopyRegion {
    /// Byte offset in the source/destination buffer
    pub buffer_offset: u64,
    /// Row length in pixels (0 = use image width, tightly packed)
    pub buffer_row_length: u32,
    /// Image height in pixels (0 = use image height, tightly packed)
    pub buffer_image_height: u32,
    /// Which texture subresource layer and mipmap level to copy
    pub image_subresource: ImageSubresourceLayers,
    /// Size of the rectangular region to copy
    pub image_extent: Extent3D<u32>,
    /// Offset within the texture to start copying from
    pub image_offset: Extent3D<i32>,
}

/// Configuration for uploading data from a staging buffer to a texture.
///
/// Describes a complete texture upload operation including source buffer,
/// target texture, and one or more copy regions for partial uploads or
/// mipmap level population.
#[derive(Debug, Clone, PartialEq, Default, monarch_builder_macro::ChainableBuilder)]
pub struct TextureUploadDesc<'a> {
    /// Target texture to upload data into
    pub texture: Handle<Texture>,
    /// Source staging buffer containing the texture data
    pub buffer: Handle<Buffer>,
    /// One or more regions to copy (supports partial uploads and mipmap levels)
    pub regions: &'a [TextureCopyRegion],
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


// Ensure handle sizes meet expectations
// Bindless resources (Buffer, Texture) use 4-byte generational indices
const _: () = assert!(std::mem::size_of::<Handle<Buffer>>() == 4);
const _: () = assert!(std::mem::size_of::<Handle<Texture>>() == 4);
// Non-bindless resources retain raw Vulkan handles
const _: () = assert!(std::mem::size_of::<Handle<Semaphore>>() == 8);
const _: () = assert!(std::mem::size_of::<Handle<BindGroupLayout>>() == 8);
const _: () = assert!(std::mem::size_of::<Handle<BindGroup>>() == 16);
const _: () = assert!(std::mem::size_of::<Handle<Shader>>() == 16);