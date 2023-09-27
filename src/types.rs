use bitflags::bitflags;
use slotmap::DefaultKey;
use std::marker::PhantomData;

use super::allocate::types::MemoryLocation;

/*
 * Resource Handle types
 */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle<T: Resource> {
    pub key:   DefaultKey,
    pub _type: PhantomData<T>,
}

impl<T: Resource> Handle<T> {
    pub fn new(key: DefaultKey) -> Self {
        Self {
            key,
            _type: PhantomData,
        }
    }
}

impl<T: Resource> Default for Handle<T> {
    fn default() -> Self {
        Self {
            key: DefaultKey::default(),
            _type: PhantomData,
        }
    }
}

pub trait Resource { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer;
impl Resource for Buffer { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture;
impl Resource for Texture { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPass;
impl Resource for RenderPass { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPassLayout;
impl Resource for RenderPassLayout { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shader;
impl Resource for Shader { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroup;
impl Resource for BindGroup { }

/*
 * Other types
 */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent2D {
    pub width:  u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent3D {
    pub width:  u32,
    pub height: u32,
    pub depth:  u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoadOp {
    Load,
    Clear,
    DontCare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreOp {
    Store,
    DontCare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureLayout {
    Undefined,
    RenderTarget,
    DepthStencil,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImageUsage: u32 {
        const Color        = 0x1;
        const DepthStencil = 0x2;
        const Sampled      = 0x4;
        const Storage      = 0x8;
        const TransferSrc  = 0xF;
        const TransferDst  = 0x10;
        const Transient    = 0x20;
        const Input        = 0x40;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BufferUsage: u32 {
        const Vertex      = 0x1;
        const Index       = 0x2;
        const Uniform     = 0x4;
        const Storage     = 0x8;
        const TransferSrc = 0xF;
        const TransferDst = 0x10;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentMode {
    Immediate,
    Mailbox,
    Fifo,
    FifoRelaxed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Undefined,
    R8G8B8A8Unorm,
    R8G8B8A8Srgb,
    R32G32B32A32Float,
    R32G32B32Float,
    R32G32Float,
    R32Float,
    D32Float,
    D24UnormS8Uint,
    D32FloatS8Uint,
}

pub enum Filter {
    Nearest,
    Linear,
}

pub enum CompareOp {
    Never,
    Less,
    Equal,
    LessOrEqual,
    Greater,
    NotEqual,
    GreaterOrEqual,
    Always,
}

pub enum WrapMode {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
    MirroredClampToEdge,
    ClampToBorder,
}

pub struct ColorTarget {
    pub load_op:     LoadOp,
    pub store_op:    StoreOp,
    pub next_usage:  TextureLayout,
    pub clear_color: [ f32; 4 ],
    pub texture:     Handle<Texture>,
}

impl Default for ColorTarget {
    fn default() -> Self {
        Self {
            load_op:     LoadOp::Clear,
            store_op:    StoreOp::Store,
            next_usage:  TextureLayout::RenderTarget,
            clear_color: [ 0.0; 4 ],
            texture:     Default::default(),
        }
    }
}

pub struct DepthTarget {
    pub load_op:          LoadOp,
    pub store_op:         StoreOp,
    pub stencil_load_op:  LoadOp,
    pub stencil_store_op: StoreOp,
    pub next_usage:       TextureLayout,
    pub clear_depth:      f32,
    pub clear_stencil:    u32,
    pub texture:          Handle<Texture>,
}

impl Default for DepthTarget {
    fn default() -> Self {
        Self {
            load_op:          LoadOp::Clear,
            store_op:         StoreOp::Store,
            stencil_load_op:  LoadOp::Clear,
            stencil_store_op: StoreOp::Store,
            next_usage:       TextureLayout::DepthStencil,
            clear_depth:      1.0,
            clear_stencil:    0,
            texture:          Default::default(),
        }
    }
}

pub struct SubpassDesc {
    pub depth_target:  bool,
    pub color_targets: Vec<usize>,
}

impl Default for SubpassDesc {
    fn default() -> Self {
        Self {
            depth_target:  false,
            color_targets: Vec::new(),
        }
    }
}

pub struct RenderPassLayoutDesc {
    pub depth_target_format: Option<ImageFormat>,
    pub subpasses:           Vec<SubpassDesc>,
}

impl Default for RenderPassLayoutDesc {
    fn default() -> Self {
        Self {
            depth_target_format: None,
            subpasses:           Vec::new(),
        }
    }
}

pub struct RenderPassDesc {
    pub debug_name:    Option<String>,
    pub dimensions:    [ u32; 3 ],
    pub layout:        Handle<RenderPassLayout>,
    pub depth_target:  DepthTarget,
    pub color_targets: Vec<ColorTarget>,
}

impl Default for RenderPassDesc {
    fn default() -> Self {
        Self {
            debug_name:    None,
            dimensions:    [ 0; 3 ],
            layout:        Default::default(),
            depth_target:  DepthTarget::default(),
            color_targets: vec![ ColorTarget::default() ],
        }
    }
}

pub struct SamplerDesc {
    pub debug_name:        Option<String>,
    pub mag_filter:        Filter,
    pub min_filter:        Filter,
    pub wrap_mode:         WrapMode,
    pub compare_op:        Option<CompareOp>,
    pub enable_anisotropy: bool,
}

impl Default for SamplerDesc {
    fn default() -> Self {
        Self {
            debug_name:        None,
            mag_filter:        Filter::Linear,
            min_filter:        Filter::Linear,
            wrap_mode:         WrapMode::Repeat,
            compare_op:        None,
            enable_anisotropy: true,
        }
    }
}

pub struct TextureDesc {
    pub debug_name: Option<String>,
    pub dimensions: [ u32; 3 ],
    pub mip_levels: u32,
    pub format:     ImageFormat,
    pub usage:      ImageUsage,
    pub sampler:    Option<SamplerDesc>,
}

impl Default for TextureDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            dimensions: [ 0; 3 ],
            mip_levels: 1,
            format:     ImageFormat::R8G8B8A8Unorm,
            usage:      ImageUsage::Color,
            sampler:    None,
        }
    }
}

pub struct BufferDesc {
    pub debug_name: Option<String>,
    pub size:       usize,
    pub usage:      BufferUsage,
    pub location:   MemoryLocation,
}

impl Default for BufferDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            size:       0,
            usage:      BufferUsage::Vertex,
            location:   MemoryLocation::GpuOnly,
        }
    }
}

pub struct TextureUploadDesc {
    pub texture:     Handle<Texture>,
    pub buffer:      Handle<Buffer>,
    pub byte_offset: usize,
}

pub struct ShaderEntry {
    pub byte_code:   Vec<u8>,
    pub entry_point: String,
}

pub struct ShaderDesc {
    pub debug_name:      Option<String>,
    pub vertex_shader:   ShaderEntry,
    pub fragment_shader: ShaderEntry,
}
