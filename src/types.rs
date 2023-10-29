use bitflags::bitflags;
use slotmap::DefaultKey;
use std::marker::PhantomData;

use super::allocate::types::MemoryLocation;

pub enum MonarchBackend {
    Vulkan,
}

/*
 * Resource Handle types
 */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle<T: Resource> {
    pub(crate) key:  DefaultKey,
    pub(crate) kind: PhantomData<T>,
}

impl<T: Resource> Handle<T> {
    pub fn new(key: DefaultKey) -> Self {
        Self {
            key,
            kind: PhantomData,
        }
    }
}

impl<T: Resource> Default for Handle<T> {
    fn default() -> Self {
        Self {
            key:  DefaultKey::default(),
            kind: PhantomData,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroupLayout;
impl Resource for BindGroupLayout { }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Semaphore;
impl Resource for Semaphore { }

/*
 * Other types
 */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent2D<T> {
    pub width:  T,
    pub height: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Offset2D<T> {
    pub x: T,
    pub y: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent3D<T> {
    pub width:  T,
    pub height: T,
    pub depth:  T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect2D<O, E> {
    pub offset: Offset2D<O>,
    pub extent: Extent2D<E>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba<T> {
    pub r: T,
    pub g: T,
    pub b: T,
    pub a: T,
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
        const Empty        = 0x0;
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
        const Empty       = 0x0;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filter {
    Nearest,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WrapMode {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
    MirroredClampToEdge,
    ClampToBorder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandPoolType {
    Graphics,
    Compute,
    Transfer,
}

pub struct ColorTarget {
    pub load_op:     LoadOp,
    pub store_op:    StoreOp,
    pub next_usage:  TextureLayout,
    pub clear_color: Rgba<f32>,
    pub texture:     Handle<Texture>,
}

impl Default for ColorTarget {
    fn default() -> Self {
        Self {
            load_op:     LoadOp::Clear,
            store_op:    StoreOp::Store,
            next_usage:  TextureLayout::RenderTarget,
            clear_color: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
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
    pub depth_input:   bool,
    pub color_targets: Vec<usize>,
    pub color_inputs:  Vec<usize>,
}

impl Default for SubpassDesc {
    fn default() -> Self {
        Self {
            depth_target:  false,
            depth_input:   false,
            color_targets: Vec::new(),
            color_inputs:  Vec::new(),
        }
    }
}

pub struct RenderPassLayoutDesc {
    pub depth_target_format:  Option<ImageFormat>,
    pub color_target_formats: Vec<ImageFormat>,
    pub subpasses:            Vec<SubpassDesc>,
}

impl Default for RenderPassLayoutDesc {
    fn default() -> Self {
        Self {
            depth_target_format:  None,
            color_target_formats: Vec::new(),
            subpasses:            Vec::new(),
        }
    }
}

pub struct RenderPassDesc {
    pub debug_name:    Option<String>,
    pub dimensions:    Extent3D<u32>,
    pub layout:        Handle<RenderPassLayout>,
    pub depth_target:  DepthTarget,
    pub color_targets: Vec<ColorTarget>,
}

impl Default for RenderPassDesc {
    fn default() -> Self {
        Self {
            debug_name:    None,
            dimensions:    Extent3D { width: 0, height: 0, depth: 1 },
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


#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VertexInputRate {
    Vertex,
    Instance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrimitiveTopology {
    PointList,
    LineList,
    LineStrip,
    TriangleList,
    TriangleStrip,
    TriangleFan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrontFace {
    Clockwise,
    CounterClockwise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolygonMode {
    Fill,
    Line,
    Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StencilOp {
    Keep,
    Zero,
    Replace,
    IncrementAndClamp,
    DecrementAndClamp,
    Invert,
    IncrementAndWrap,
    DecrementAndWrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendFactor {
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    DstColor,
    OneMinusDstColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    DstAlpha,
    OneMinusDstAlpha,
    ConstantColor,
    OneMinusConstantColor,
    ConstantAlpha,
    OneMinusConstantAlpha,
    SrcAlphaSaturate,
    Src1Color,
    OneMinusSrc1Color,
    Src1Alpha,
    OneMinusSrc1Alpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendOp {
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogicOp {
    Clear,
    And,
    AndReverse,
    Copy,
    AndInverted,
    NoOp,
    Xor,
    Or,
    Nor,
    Equivalent,
    Invert,
    OrReverse,
    CopyInverted,
    OrInverted,
    Nand,
    Set,
}

/*
 * Bind Group stuff
 */

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingType {
    Sampler,
    CombinedImageSampler,
    SampledImage,
    StorageImage,
    UniformTexelBuffer,
    StorageTexelBuffer,
    UniformBuffer,
    StorageBuffer,
    InputAttachment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Binding {
    Sampler(Handle<Texture>),
    CombinedImageSampler(Handle<Texture>),
    SampledImage(Handle<Texture>),
    StorageImage(Handle<Texture>),
    UniformTexelBuffer(Handle<Buffer>),
    StorageTexelBuffer(Handle<Buffer>),
    UniformBuffer(Handle<Buffer>),
    StorageBuffer(Handle<Buffer>),
    InputAttachment(Handle<Texture>),
}

impl Binding {
    pub(crate) fn get_type(&self) -> BindingType {
        match self {
            Binding::Sampler(_)              => BindingType::Sampler,
            Binding::CombinedImageSampler(_) => BindingType::CombinedImageSampler,
            Binding::SampledImage(_)         => BindingType::SampledImage,
            Binding::StorageImage(_)         => BindingType::StorageImage,
            Binding::UniformTexelBuffer(_)   => BindingType::UniformTexelBuffer,
            Binding::StorageTexelBuffer(_)   => BindingType::StorageTexelBuffer,
            Binding::UniformBuffer(_)        => BindingType::UniformBuffer,
            Binding::StorageBuffer(_)        => BindingType::StorageBuffer,
            Binding::InputAttachment(_)      => BindingType::InputAttachment,
        }
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ShaderStage: u32 {
        const Vertex   = 0x1;
        const Fragment = 0x2;
        const Compute  = 0x4;
        const Graphics = 0x3;
        const All      = 0x7;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindingLayout {
    pub binding_type: BindingType,
    pub count:        u32,
    pub shader_stage: ShaderStage,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BindGroupLayoutDesc {
    pub bindings:         Vec<BindingLayout>,
    pub variable_binding: Option<BindingLayout>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BindGroupDesc {
    pub layout:   Handle<BindGroupLayout>,
    pub bindings: Vec<Binding>,
}

/*
 * Shader Stuff
 */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferAttributes {
    pub offset: u32,
    pub format: ImageFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BufferBinding {
    pub stride:     u32,
    pub attributes: Vec<BufferAttributes>,
    pub input_rate: VertexInputRate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBias {
    pub constant_factor: f32,
    pub clamp:           f32,
    pub slope_factor:    f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBounds {
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthTest {
    pub compare: CompareOp,
    pub write:   bool,
    pub bounds:  Option<DepthBounds>,
    pub bias:    Option<DepthBias>,
    pub clamp:   bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StencilOpDesc {
    pub compare:      CompareOp,
    pub fail:         StencilOp,
    pub pass:         StencilOp,
    pub depth_fail:   StencilOp,
    pub compare_mask: u32,
    pub write_mask:   u32,
    pub reference:    u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StencilTest {
    pub front: StencilOpDesc,
    pub back:  StencilOpDesc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlendAttachment {
    pub src_color_factor: BlendFactor,
    pub dst_color_factor: BlendFactor,
    pub color_op:         BlendOp,
    pub src_alpha_factor: BlendFactor,
    pub dst_alpha_factor: BlendFactor,
    pub alpha_op:         BlendOp,
    pub color_write_mask: u8,
}

pub enum BlendState {
    None,
    Blend {
        attachments:    Vec<Option<BlendAttachment>>,
        constant_color: Option<Rgba<f32>>,
    },
    Logic {
        operation: LogicOp,
    },
}

pub struct GraphicsStateDesc {
    pub depth_test:           Option<DepthTest>,
    pub stencil_test:         Option<StencilTest>,
    pub blend_state:          BlendState,
    pub primitive_topology:   PrimitiveTopology,
    pub enable_cull:          bool,
    pub front_face:           FrontFace,
    pub line_width:           f32,
    pub polygon_mode:         PolygonMode,
    pub buffer_bindings:      Vec<BufferBinding>,
    pub color_formats:        Vec<ImageFormat>,
    pub depth_stencil_format: Option<ImageFormat>,
}

pub struct ShaderEntry {
    pub byte_code:   Vec<u8>,
    pub entry_point: String,
}

pub struct ShaderDesc {
    pub debug_name:      Option<String>,
    pub vertex_shader:   ShaderEntry,
    pub fragment_shader: ShaderEntry,
    pub bind_groups:     Vec<Handle<BindGroupLayout>>,
    pub graphics_state:  GraphicsStateDesc,
}
