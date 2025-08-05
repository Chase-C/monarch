use bitflags::bitflags;

use crate::types::{
    primitives::{Rgba, Rect2D},
    resources::{Handle, Texture},
};

/// Pixel formats for textures and render targets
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

/// Bitflags for texture aspect selection
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImageAspect: u32 {
        const Color    = 0x1;
        const Depth    = 0x2;
        const Stencil  = 0x4;
        const Metadata = 0x8;
    }
}

/// Bitflags for texture usage patterns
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

/// Bitflags for buffer usage patterns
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

/// Memory layout states for textures
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureLayout {
    Undefined,
    RenderTarget,
    DepthStencil,
}

/// Operations to perform when loading attachment data
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoadOp {
    Load,
    Clear,
    /// Previous contents undefined - use when you don't need them for performance
    DontCare,
}

/// Operations to perform when storing attachment data
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreOp {
    Store,
    DontCare,
}

/// Texture sampling filter modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filter {
    Nearest,
    Linear,
}

/// Texture coordinate wrapping modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WrapMode {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
    MirroredClampToEdge,
    ClampToBorder,
}

/// Vertex input data frequency
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputRate {
    Vertex,
    Instance,
}

/// Primitive assembly topology
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrimitiveTopology {
    PointList,
    LineList,
    LineStrip,
    TriangleList,
    TriangleStrip,
    TriangleFan,
}

/// Front-facing triangle winding order
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrontFace {
    Clockwise,
    CounterClockwise,
}

/// Polygon rasterization mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolygonMode {
    Fill,
    Line,
    Point,
}

/// Depth and stencil comparison operations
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

/// Stencil buffer update operations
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

/// Color blending factors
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

/// Color blending operations
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendOp {
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
}

/// Logical pixel operations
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

/// Configuration for a color render target
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct ColorTarget {
    /// How to load existing color data
    pub load_op: LoadOp,
    /// How to store rendered color data
    pub store_op: StoreOp,
    /// Layout to transition to after rendering
    pub next_usage: TextureLayout,
    /// Clear color when load_op is Clear
    pub clear_color: Rgba<f32>,
    /// Target texture handle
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

/// Configuration for a depth/stencil render target
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DepthTarget {
    /// How to load existing depth data
    pub load_op: LoadOp,
    /// How to store rendered depth data
    pub store_op: StoreOp,
    /// How to load existing stencil data
    pub stencil_load_op: LoadOp,
    /// How to store rendered stencil data
    pub stencil_store_op: StoreOp,
    /// Layout to transition to after rendering
    pub next_usage: TextureLayout,
    /// Clear depth value when load_op is Clear
    pub clear_depth: f32,
    /// Clear stencil value when stencil_load_op is Clear
    pub clear_stencil: u32,
    /// Target texture handle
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

/// Configuration for a render subpass
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SubpassDesc {
    /// Whether this subpass writes to depth target
    pub depth_target: bool,
    /// Whether this subpass reads from depth as input
    pub depth_input: bool,
    /// Indices of color targets this subpass writes to
    #[builder(into)]
    pub color_targets: Vec<usize>,
    /// Indices of color attachments this subpass reads as input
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

/// Viewport transformation configuration
#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct Viewport {
    /// Screen bounds for viewport transformation
    pub bounds: Rect2D<f32, f32>,
    /// Minimum depth value (typically 0.0)
    pub min_depth: f32,
    /// Maximum depth value (typically 1.0)
    pub max_depth: f32,
}

/// Configuration for rendering area and parameters
#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DrawArea {
    /// Number of draw calls in this area
    pub draw_count: u32,
    /// Optional bounds for draw area
    pub bounds: Option<Rect2D<i32, u32>>,
    /// Optional viewport configuration
    pub viewport: Option<Viewport>,
    /// Optional scissor test rectangle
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

/// Configuration for a render pass
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct PassRendererDesc {
    /// Drawing area and viewport configuration
    pub draw_area: DrawArea,
    /// Color render targets
    #[builder(into)]
    pub color_attachments: Vec<Handle<Texture>>,
    /// Optional depth/stencil render target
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