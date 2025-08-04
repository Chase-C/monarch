use bitflags::bitflags;

use crate::types::{
    primitives::{Rgba, Rect2D},
    resources::{Handle, Texture},
};

// Image and buffer formats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Undefined,
    R8G8B8A8Unorm,
    R8G8B8A8SRGB,
    B8G8R8A8Unorm,
    B8G8R8A8SRGB,
    R32G32B32A32Float,
    R32G32B32Float,
    R32G32Float,
    R32Float,
    D32Float,
    D24UnormS8Uint,
    D32FloatS8Uint,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImageAspect: u32 {
        const Color    = 0x1;
        const Depth    = 0x2;
        const Stencil  = 0x4;
        const Metadata = 0x8;
    }
}

// Resource usage flags
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImageUsage: u32 {
        const Empty        = 0x0;
        const Color        = 0x1;
        const DepthStencil = 0x2;
        const Sampled      = 0x4;
        const Storage      = 0x8;
        const TransferSrc  = 0x10;
        const TransferDst  = 0x20;
        const Transient    = 0x40;
        const Input        = 0x80;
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
        const TransferSrc = 0x10;
        const TransferDst = 0x20;
    }
}

// Texture states and operations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureLayout {
    Undefined,
    RenderTarget,
    DepthStencil,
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

// Sampling and filtering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filter {
    Nearest,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WrapMode {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
    MirroredClampToEdge,
    ClampToBorder,
}

// Graphics pipeline configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputRate {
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

// Depth and stencil testing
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

// Blending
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

// Render pass and rendering descriptors
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct ColorTarget {
    pub load_op: LoadOp,
    pub store_op: StoreOp,
    pub next_usage: TextureLayout,
    pub clear_color: Rgba<f32>,
    pub texture: Handle<Texture>,
}

impl Default for ColorTarget {
    fn default() -> Self {
        Self {
            load_op: LoadOp::Clear,
            store_op: StoreOp::Store,
            next_usage: TextureLayout::RenderTarget,
            clear_color: Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            texture: Default::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DepthTarget {
    pub load_op: LoadOp,
    pub store_op: StoreOp,
    pub stencil_load_op: LoadOp,
    pub stencil_store_op: StoreOp,
    pub next_usage: TextureLayout,
    pub clear_depth: f32,
    pub clear_stencil: u32,
    pub texture: Handle<Texture>,
}

impl Default for DepthTarget {
    fn default() -> Self {
        Self {
            load_op: LoadOp::Clear,
            store_op: StoreOp::Store,
            stencil_load_op: LoadOp::Clear,
            stencil_store_op: StoreOp::Store,
            next_usage: TextureLayout::DepthStencil,
            clear_depth: 1.0,
            clear_stencil: 0,
            texture: Default::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SubpassDesc {
    pub depth_target: bool,
    pub depth_input: bool,
    #[builder(into)]
    pub color_targets: Vec<usize>,
    #[builder(into)]
    pub color_inputs: Vec<usize>,
}

impl Default for SubpassDesc {
    fn default() -> Self {
        Self {
            depth_target: false,
            depth_input: false,
            color_targets: Vec::new(),
            color_inputs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct Viewport {
    pub bounds: Rect2D<f32, f32>,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DrawArea {
    pub draw_count: u32,
    pub bounds: Option<Rect2D<i32, u32>>,
    pub viewport: Option<Viewport>,
    pub scissor: Option<Rect2D<i32, u32>>,
}

impl Default for DrawArea {
    fn default() -> Self {
        Self {
            draw_count: 1,
            bounds: None,
            viewport: None,
            scissor: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct PassRendererDesc {
    pub draw_area: DrawArea,
    #[builder(into)]
    pub color_attachments: Vec<Handle<Texture>>,
    pub depth_stencil_attachment: Option<Handle<Texture>>,
}

impl Default for PassRendererDesc {
    fn default() -> Self {
        Self {
            draw_area: DrawArea::default(),
            color_attachments: Vec::new(),
            depth_stencil_attachment: None,
        }
    }
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            bounds: Rect2D {
                offset: crate::types::primitives::Offset2D { x: 0.0, y: 0.0 },
                extent: crate::types::primitives::Extent2D { width: 0.0, height: 0.0 },
            },
            min_depth: 0.0,
            max_depth: 1.0,
        }
    }
}