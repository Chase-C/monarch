use std::marker::PhantomData;

use std::ops::Range as StdRange;

use crate::types::{
    MemoryLocation,
    primitives::{Extent3D, Range},
    rendering::{
        BorderColor, BufferUsage, CompareOp, Filter, ImageAspect, ImageFormat, ImageUsage, MipmapMode, WrapMode,
    },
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
    pub const fn new(data: T::HandleData) -> Self {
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
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Handle")
            .field("type", &std::any::type_name::<T>())
            .finish()
    }
}

impl<T: Resource> std::hash::Hash for Handle<T>
where
    T::HandleData: std::hash::Hash,
{
    fn hash<H: std::hash::Hasher>(
        &self,
        state: &mut H,
    ) {
        self.data.hash(state);
    }
}

impl<T: Resource> PartialEq for Handle<T>
where
    T::HandleData: PartialEq,
{
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.data == other.data
    }
}

impl<T: Resource> Eq for Handle<T> where T::HandleData: Eq {}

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
    /// Backend-specific handle data stored directly in `Handle<T>`.
    type HandleData: Copy + Send + Sync + 'static;
}

/// Marker type for GPU buffer resources
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer;

// Buffer handles are resource-registry keys. Use
// `ResourceManager::buffer_gpu_ptr` when shader-visible device addresses are needed.
impl Resource for Buffer {
    type HandleData = slotmap::DefaultKey;
}

/// Marker type for GPU texture/image resources (2D/3D textures, render targets, depth buffers)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture;

// Texture handles are resource-registry keys. Use
// `ResourceManager::texture_bindless_index` for the shader-visible bindless index.
impl Resource for Texture {
    type HandleData = slotmap::DefaultKey;
}

/// Marker type for GPU sampler resources.
///
/// Samplers are created dynamically via [`crate::gpu::ResourceManager::create_sampler`]
/// and referenced in shaders through the index returned by
/// [`crate::gpu::ResourceManager::sampler_bindless_index`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sampler;

impl Resource for Sampler {
    type HandleData = slotmap::DefaultKey;
}

/// Marker type for compiled shader programs (graphics or compute pipelines)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shader;

impl Resource for Shader {
    type HandleData = slotmap::DefaultKey;
}

/// Marker type for GPU synchronization semaphores used for timeline synchronization
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Semaphore;

impl Resource for Semaphore {
    type HandleData = slotmap::DefaultKey;
}

/// Configuration for texture sampling behavior.
///
/// Defines how the GPU samples textures during rendering, including filtering,
/// coordinate wrapping, and optional depth comparison for shadow mapping.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplerDesc<'a> {
    /// Optional debug name for identification in debugging tools
    pub debug_name: Option<&'a str>,
    /// Magnification filter when texture is larger than rendered size
    pub mag_filter: Filter,
    /// Minification filter when texture is smaller than rendered size
    pub min_filter: Filter,
    /// Mipmap filtering mode between mip levels
    pub mipmap_mode: MipmapMode,
    /// Texture coordinate wrapping behavior (repeat, clamp, mirror)
    pub wrap_mode: WrapMode,
    /// Optional depth comparison operation for shadow mapping (None = disabled)
    pub compare_op: Option<CompareOp>,
    /// Anisotropic filtering max level (None = disabled, Some(16.0) = max quality)
    pub anisotropy: Option<f32>,
    /// LOD clamp range (None = 0.0..f32::MAX, i.e., no clamping)
    pub lod_clamp: Option<StdRange<f32>>,
    /// LOD bias for mipmap selection (None = 0.0)
    pub lod_bias: Option<f32>,
    /// Border color for ClampToBorder wrap mode
    pub border_color: BorderColor,
}

impl SamplerDesc<'_> {
    const BASE: Self = Self {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::Repeat,
        compare_op: None,
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    };

    pub const fn linear_repeat() -> Self {
        Self::BASE
    }

    pub const fn linear_clamp() -> Self {
        Self {
            wrap_mode: WrapMode::ClampToEdge,
            ..Self::BASE
        }
    }

    pub const fn nearest_repeat() -> Self {
        Self {
            mag_filter: Filter::Nearest,
            min_filter: Filter::Nearest,
            mipmap_mode: MipmapMode::Nearest,
            ..Self::BASE
        }
    }

    pub const fn nearest_clamp() -> Self {
        Self {
            mag_filter: Filter::Nearest,
            min_filter: Filter::Nearest,
            mipmap_mode: MipmapMode::Nearest,
            wrap_mode: WrapMode::ClampToEdge,
            ..Self::BASE
        }
    }

    pub const fn linear_mirror() -> Self {
        Self {
            wrap_mode: WrapMode::MirroredRepeat,
            ..Self::BASE
        }
    }

    pub const fn linear_clamp_aniso(max_anisotropy: f32) -> Self {
        Self {
            wrap_mode: WrapMode::ClampToEdge,
            anisotropy: Some(max_anisotropy),
            ..Self::BASE
        }
    }

    pub const fn shadow() -> Self {
        Self {
            wrap_mode: WrapMode::ClampToEdge,
            compare_op: Some(CompareOp::LessOrEqual),
            ..Self::BASE
        }
    }
}

impl Default for SamplerDesc<'_> {
    fn default() -> Self {
        Self::linear_repeat()
    }
}

/// Dimensionality of a GPU texture image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureDimension {
    D1,
    D2,
    D3,
}

/// Configuration for creating GPU textures.
///
/// Defines all properties needed to allocate GPU texture memory and create
/// the underlying image resource. Supports 1D, 2D, and 3D textures with mipmapping.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureDesc<'a> {
    /// Optional debug name for identification in debugging tools
    pub debug_name: Option<&'a str>,
    /// Texture dimensionality.
    pub dimension: TextureDimension,
    /// Texture dimensions [width, height, depth].
    pub dimensions: [u32; 3],
    /// Number of mipmap levels (1 = no mipmapping)
    pub mip_levels: u32,
    /// Pixel format (RGBA8, depth formats, etc.)
    pub format: ImageFormat,
    /// Intended usage patterns (sampled, render target, transfer operations)
    pub usage: ImageUsage,
}

impl Default for TextureDesc<'_> {
    fn default() -> Self {
        Self {
            debug_name: None,
            dimension: TextureDimension::D2,
            dimensions: [0; 3],
            mip_levels: 1,
            format: ImageFormat::R8G8B8A8Unorm,
            usage: ImageUsage::ColorAttachment,
        }
    }
}

/// Buffer allocation strategy.
///
/// `Managed` suballocates from pooled memory and is the default for most buffers.
/// `Dedicated` requests a standalone allocation for unusually large buffers or
/// resources that benefit from driver-dedicated memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferScheme {
    Dedicated,
    Managed,
}

/// Configuration for creating GPU buffers.
///
/// Defines all properties needed to allocate GPU buffer memory including size,
/// usage patterns, and memory location strategy. Supports vertex data, uniforms,
/// staging buffers, and compute storage.
#[derive(Debug, Clone, PartialEq)]
pub struct BufferDesc<'a> {
    /// Optional debug name for identification in debugging tools
    pub debug_name: Option<&'a str>,
    /// Size of the buffer in bytes
    pub size: usize,
    /// Intended usage patterns (vertex, uniform, storage, transfer operations)
    pub usage: BufferUsage,
    /// Memory allocation strategy (GPU-only, CPU-visible, etc.)
    pub location: MemoryLocation,
    //pub default_data: Option<Vec<u8>>,
    pub scheme: BufferScheme,
}

impl Default for BufferDesc<'_> {
    fn default() -> Self {
        Self {
            debug_name: None,
            size: 0,
            usage: BufferUsage::Storage,
            location: MemoryLocation::GpuOnly,
            scheme: BufferScheme::Managed,
        }
    }
}

/// Configuration for creating GPU synchronization semaphores.
///
/// Timeline semaphores provide fine-grained synchronization between GPU operations
/// and CPU-GPU coordination with incrementing counter values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SemaphoreDesc<'a> {
    /// Optional debug name for identification in debugging tools
    pub debug_name: Option<&'a str>,
    /// Initial timeline value (typically 0)
    pub initial_value: u64,
}

/// Specification for texture subresource layers in copy operations.
///
/// Defines which part of a texture to access during transfer operations,
/// including specific mipmap levels and array layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSubresourceLayers {
    /// Which aspect of the image to access (color, depth, stencil)
    pub aspect_mask: ImageAspect,
    /// Specific mipmap level to access (0 = highest resolution)
    pub mip_level: u32,
    /// Range of array layers for texture arrays (typically first=0, length=1)
    pub layer_range: Range<u32>,
}

/// Region specification for buffer-texture copy operations (both directions).
///
/// Defines a rectangular region within a texture and corresponding buffer layout
/// for efficient data transfer operations like texture uploads and readback.
#[derive(Debug, Clone, PartialEq)]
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

/// Direction of texture copy operations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TextureCopyDirection {
    #[default]
    BufferToTexture,
    TextureToBuffer,
}

/// Configuration for copying data between a buffer and texture.
///
/// Describes a complete texture copy operation including source/target
/// buffer, source/target texture, and one or more copy regions for partial
/// uploads or mipmap level population.
///
/// `copy_texture` does not perform synchronization or layout transitions.
/// Callers must transition `texture` to `ImageLayout::TransferDst` before
/// `BufferToTexture`, and to `ImageLayout::TransferSrc` before
/// `TextureToBuffer`, using `insert_barriers` or equivalent backend sync. Host
/// readback after `TextureToBuffer` also requires waiting for GPU completion
/// before reading the destination buffer.
///
/// `regions` must contain at least one entry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextureCopyDesc<'a> {
    /// Direction of the copy operation.
    pub direction: TextureCopyDirection,
    /// Texture to copy data from/into.
    pub texture: Handle<Texture>,
    /// Buffer to copy data from/into.
    pub buffer: Handle<Buffer>,
    /// One or more regions to copy (supports partial uploads and mipmap levels).
    /// Must contain at least one entry.
    pub regions: &'a [TextureCopyRegion],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferCopyRegion {
    pub src_offset: u64,
    pub dst_offset: u64,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BufferCopyDesc<'a> {
    /// Source buffer to copy data from
    pub src_buffer: Handle<Buffer>,
    /// Destination buffer to copy data into
    pub dst_buffer: Handle<Buffer>,
    /// One or more regions to copy
    pub regions: &'a [BufferCopyRegion],
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SliceToBufferCopyDesc<'a, T: Copy> {
    /// Source slice to copy data from
    pub slice: &'a [T],
    /// Destination buffer to copy data into
    pub buffer: Handle<Buffer>,
    /// Offset into the destination buffer
    pub offset: usize,
}

impl Default for ImageSubresourceLayers {
    fn default() -> Self {
        Self {
            aspect_mask: ImageAspect::Color,
            mip_level: 0,
            layer_range: Range { first: 0, length: 1 },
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
const _: () = assert!(std::mem::size_of::<Handle<Buffer>>() == std::mem::size_of::<slotmap::DefaultKey>());
const _: () = assert!(std::mem::size_of::<Handle<Texture>>() == std::mem::size_of::<slotmap::DefaultKey>());
const _: () = assert!(std::mem::size_of::<Handle<Sampler>>() == std::mem::size_of::<slotmap::DefaultKey>());
const _: () = assert!(std::mem::size_of::<Handle<Semaphore>>() == std::mem::size_of::<slotmap::DefaultKey>());
const _: () = assert!(std::mem::size_of::<Handle<Shader>>() == std::mem::size_of::<slotmap::DefaultKey>());
