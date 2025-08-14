use bitflags::bitflags;

use crate::types::{
    primitives::{Rgba, Rect2D},
    resources::{Handle, Texture},
};

/// Pixel formats for textures and render targets
///
/// Defines the memory layout and interpretation of pixel data.
/// SRGB variants provide automatic gamma correction for color-accurate rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// No format specified (invalid for most operations)
    Undefined,
    /// 8-bit RGBA with linear color space
    R8G8B8A8Unorm,
    /// 8-bit RGBA with sRGB gamma correction
    R8G8B8A8SRGB,
    /// 8-bit BGRA with linear color space (common for swapchains)
    B8G8R8A8Unorm,
    /// 8-bit BGRA with sRGB gamma correction
    B8G8R8A8SRGB,
    /// 32-bit floating point RGBA (HDR color)
    R32G32B32A32Float,
    /// 32-bit floating point RGB
    R32G32B32Float,
    /// 32-bit floating point RG (e.g., normals, velocity)
    R32G32Float,
    /// 32-bit floating point R (e.g., heightmaps)
    R32Float,
    /// 32-bit floating point depth buffer
    D32Float,
    /// 24-bit depth + 8-bit stencil buffer
    D24UnormS8Uint,
    /// 32-bit floating point depth + 8-bit stencil buffer
    D32FloatS8Uint,
}

impl ImageFormat {
    /// Returns the image aspects supported by this format
    ///
    /// This is used to determine which attachment types can be used with a format:
    /// - Depth-only formats should not be used as stencil attachments
    /// - Color formats should not be used as depth attachments
    pub const fn aspects(&self) -> ImageAspect {
        match self {
            // Depth-only formats
            Self::D32Float => ImageAspect::Depth,
            // Depth + stencil formats
            Self::D24UnormS8Uint | Self::D32FloatS8Uint => {
                ImageAspect::Depth.union(ImageAspect::Stencil)
            },
            // All other formats are color formats
            _ => ImageAspect::Color,
        }
    }

    /// Returns true if this format contains depth data
    pub const fn has_depth(&self) -> bool {
        self.aspects().intersects(ImageAspect::Depth)
    }

    /// Returns true if this format contains stencil data
    pub const fn has_stencil(&self) -> bool {
        self.aspects().intersects(ImageAspect::Stencil)
    }
}

bitflags! {
    /// Bitflags for selecting which aspects of an image to operate on
    ///
    /// Used in barriers and subresource operations to specify whether
    /// to affect color data, depth data, stencil data, or metadata.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImageAspect: u32 {
        /// Color data (RGBA channels)
        const Color    = 0x1;
        /// Depth buffer data
        const Depth    = 0x2;
        /// Stencil buffer data
        const Stencil  = 0x4;
        /// Sparse resource metadata
        const Metadata = 0x8;
    }
}

bitflags! {
    /// Bitflags for texture usage patterns
    ///
    /// Determines how a texture can be used throughout its lifetime.
    /// Must be specified at creation time to enable proper memory allocation and layout optimization.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ImageUsage: u32 {
        /// No usage specified
        const Empty        = 0x0;
        /// Used as color render target
        const Color        = 0x1;
        /// Used as depth/stencil render target
        const DepthStencil = 0x2;
        /// Used for texture sampling in shaders
        const Sampled      = 0x4;
        /// Used for unordered access (compute shaders)
        const Storage      = 0x8;
        /// Used as source for copy operations
        const TransferSrc  = 0x10;
        /// Used as destination for copy operations
        const TransferDst  = 0x20;
        /// Lazily allocated, may not persist between render passes
        const Transient    = 0x40;
        /// Used as input attachment in render subpasses
        const Input        = 0x80;
    }
}

bitflags! {
    /// Bitflags for buffer usage patterns
    ///
    /// Specifies how a buffer will be used, enabling driver optimizations.
    /// Multiple usage types can be combined when a buffer serves multiple purposes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BufferUsage: u32 {
        /// No usage specified
        const Empty       = 0x0;
        /// Vertex attribute data
        const Vertex      = 0x1;
        /// Index data for indexed drawing
        const Index       = 0x2;
        /// Uniform/constant buffer data
        const Uniform     = 0x4;
        /// Storage buffer for compute shaders
        const Storage     = 0x8;
        /// Source for copy operations
        const TransferSrc = 0x10;
        /// Destination for copy operations
        const TransferDst = 0x20;
    }
}

/// Memory layout states for textures during rendering operations
///
/// Textures must transition between layouts for optimal access patterns.
/// The GPU automatically handles layout transitions during render passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureLayout {
    /// Undefined layout (initial state, transition required)
    Undefined,
    /// Optimal for presentation or color attachment access
    RenderTarget,
    /// Optimal for depth/stencil attachment access
    DepthStencil,
}

/// Operations to perform when loading attachment data at render pass start
///
/// Controls how existing data in render targets is handled when beginning rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoadOp {
    /// Load existing attachment data (preserves previous content)
    Load,
    /// Clear attachment to a specified value (discards previous content)
    Clear,
    /// Previous contents undefined - use when you don't need them for performance
    DontCare,
}

/// Operations to perform when storing attachment data at render pass end
///
/// Controls whether rendered data is preserved after the render pass completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreOp {
    /// Preserve rendered data after render pass (required for later use)
    Store,
    /// Discard rendered data after render pass (performance optimization)
    DontCare,
}

/// Texture sampling filter modes for minification and magnification
///
/// Controls how texel values are interpolated when sampling between pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filter {
    /// Nearest neighbor sampling (sharp, pixelated)
    Nearest,
    /// Linear interpolation sampling (smooth, blurred)
    Linear,
}

/// Texture coordinate wrapping modes for UV coordinates outside [0,1]
///
/// Defines how texture sampling behaves when coordinates exceed the texture bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WrapMode {
    /// Repeat texture pattern infinitely
    Repeat,
    /// Repeat with mirroring every other tile
    MirroredRepeat,
    /// Clamp to edge pixel color
    ClampToEdge,
    /// Clamp to edge with mirroring
    MirroredClampToEdge,
    /// Clamp to specified border color
    ClampToBorder,
}

/// Vertex input data frequency for vertex attributes
///
/// Determines how vertex data advances through the vertex buffer during rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputRate {
    /// Advance per vertex (standard vertex attributes)
    Vertex,
    /// Advance per instance (for instanced rendering)
    Instance,
}

/// Primitive assembly topology for vertex data interpretation
///
/// Defines how vertex indices are grouped to form geometric primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrimitiveTopology {
    /// Each vertex is a separate point
    PointList,
    /// Every 2 vertices form a line segment
    LineList,
    /// Connected line segments
    LineStrip,
    /// Every 3 vertices form a triangle (most common)
    TriangleList,
    /// Connected triangles sharing edges
    TriangleStrip,
    /// Triangles radiating from first vertex
    TriangleFan,
}

/// Front-facing triangle winding order for backface culling
///
/// Determines which triangle winding order is considered front-facing
/// for culling and two-sided lighting calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrontFace {
    /// Clockwise winding is front-facing
    Clockwise,
    /// Counter-clockwise winding is front-facing (OpenGL convention)
    CounterClockwise,
}

/// Polygon rasterization mode for triangle rendering
///
/// Controls how triangles are rasterized - as filled polygons, wireframe edges, or points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolygonMode {
    /// Fill triangles with solid color (standard rendering)
    Fill,
    /// Draw triangle edges as wireframe
    Line,
    /// Draw triangle vertices as points
    Point,
}

/// Depth and stencil comparison operations for testing
///
/// Defines how incoming values are compared against existing buffer values.
/// Used in depth testing, stencil testing, and sampler shadow comparisons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompareOp {
    /// Test never passes
    Never,
    /// Pass if new < existing (common for depth testing)
    Less,
    /// Pass if new == existing
    Equal,
    /// Pass if new <= existing
    LessOrEqual,
    /// Pass if new > existing (reverse depth)
    Greater,
    /// Pass if new != existing
    NotEqual,
    /// Pass if new >= existing
    GreaterOrEqual,
    /// Test always passes (disables testing)
    Always,
}

/// Stencil buffer update operations when stencil test passes or fails
///
/// Defines how stencil buffer values are modified based on test results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StencilOp {
    /// Keep existing stencil value
    Keep,
    /// Set stencil value to zero
    Zero,
    /// Replace with reference value
    Replace,
    /// Increment value, clamp at maximum
    IncrementAndClamp,
    /// Decrement value, clamp at zero
    DecrementAndClamp,
    /// Bitwise invert stencil value
    Invert,
    /// Increment value, wrap to zero at maximum
    IncrementAndWrap,
    /// Decrement value, wrap to maximum at zero
    DecrementAndWrap,
}

/// Color blending factors for alpha blending calculations
///
/// Determines how source and destination colors are weighted in the blend equation.
/// Used to achieve transparency, additive blending, and other effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendFactor {
    /// Factor of 0.0
    Zero,
    /// Factor of 1.0
    One,
    /// Factor of source color (RGB)
    SrcColor,
    /// Factor of (1 - source color)
    OneMinusSrcColor,
    /// Factor of destination color (RGB)
    DstColor,
    /// Factor of (1 - destination color)
    OneMinusDstColor,
    /// Factor of source alpha
    SrcAlpha,
    /// Factor of (1 - source alpha) - common for standard blending
    OneMinusSrcAlpha,
    /// Factor of destination alpha
    DstAlpha,
    /// Factor of (1 - destination alpha)
    OneMinusDstAlpha,
    /// Factor of constant color
    ConstantColor,
    /// Factor of (1 - constant color)
    OneMinusConstantColor,
    /// Factor of constant alpha
    ConstantAlpha,
    /// Factor of (1 - constant alpha)
    OneMinusConstantAlpha,
    /// Factor of min(source alpha, 1 - destination alpha)
    SrcAlphaSaturate,
    /// Factor of second source color (dual-source blending)
    Src1Color,
    /// Factor of (1 - second source color)
    OneMinusSrc1Color,
    /// Factor of second source alpha
    Src1Alpha,
    /// Factor of (1 - second source alpha)
    OneMinusSrc1Alpha,
}

/// Color blending operations for combining source and destination colors
///
/// Defines the mathematical operation applied to weighted source and destination values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendOp {
    /// Source + destination (standard blending)
    Add,
    /// Source - destination
    Subtract,
    /// Destination - source
    ReverseSubtract,
    /// min(source, destination)
    Min,
    /// max(source, destination)
    Max,
}

/// Logical pixel operations for bitwise framebuffer operations
///
/// Performs bitwise logical operations between source and destination pixels.
/// Alternative to alpha blending for specialized effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogicOp {
    /// Set all bits to 0
    Clear,
    /// Bitwise AND
    And,
    /// Source AND (NOT destination)
    AndReverse,
    /// Copy source (no operation on destination)
    Copy,
    /// (NOT source) AND destination
    AndInverted,
    /// No operation (preserve destination)
    NoOp,
    /// Bitwise XOR
    Xor,
    /// Bitwise OR
    Or,
    /// Bitwise NOR (NOT (source OR destination))
    Nor,
    /// Bitwise equivalence (NOT (source XOR destination))
    Equivalent,
    /// Bitwise NOT destination
    Invert,
    /// Source OR (NOT destination)
    OrReverse,
    /// Copy inverted source
    CopyInverted,
    /// (NOT source) OR destination
    OrInverted,
    /// Bitwise NAND (NOT (source AND destination))
    Nand,
    /// Set all bits to 1
    Set,
}

/// Configuration for a color render target in a render pass
///
/// Specifies how to handle loading and storing color data when rendering
/// to a texture attachment. Used with render passes to control data flow.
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

/// Configuration for a depth/stencil render target in a render pass
///
/// Manages depth testing and stencil operations for 3D rendering.
/// Separate load/store operations for depth and stencil data allow fine-grained control.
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

/// Configuration for a render subpass within a render pass
///
/// Defines which attachments a subpass reads from and writes to.
/// Enables advanced rendering techniques like deferred shading by allowing
/// multiple subpasses to share attachment data efficiently.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SubpassDesc {
    /// Whether this subpass writes to the depth/stencil attachment
    pub depth_target: bool,
    /// Whether this subpass reads from the depth attachment as input (for techniques like depth peeling)
    pub depth_input: bool,
    /// Indices of color attachments this subpass renders to
    #[builder(into)]
    pub color_targets: Vec<usize>,
    /// Indices of color attachments this subpass reads as input (for deferred shading, post-processing)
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

/// Viewport transformation configuration for screen space mapping
///
/// Defines how normalized device coordinates (-1 to 1) are mapped to screen pixels.
/// The depth range controls Z-buffer precision distribution.
#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct Viewport {
    /// Screen bounds for viewport transformation
    pub bounds: Rect2D<f32, f32>,
    /// Minimum depth value (typically 0.0)
    pub min_depth: f32,
    /// Maximum depth value (typically 1.0)
    pub max_depth: f32,
}

/// Configuration for rendering area and draw parameters
///
/// Specifies the region and constraints for draw operations.
/// Used to optimize rendering by limiting work to specific screen regions.
#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DrawArea {
    /// Expected number of draw calls in this area (used for optimization hints)
    pub draw_count: u32,
    /// Optional render area bounds to limit rendering work (pixels outside are undefined)
    pub bounds: Option<Rect2D<i32, u32>>,
    /// Optional viewport transformation (if None, uses full render target size)
    pub viewport: Option<Viewport>,
    /// Optional scissor rectangle for clipping (discards fragments outside this region)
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

/// Configuration for a render pass execution
///
/// Defines the complete rendering setup including draw area, color targets,
/// and optional depth buffer. Used with `begin_rendering()` to start a render pass.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct PassRendererDesc {
    /// Drawing area and viewport configuration for this render pass
    pub draw_area: DrawArea,
    /// Color textures to render to (up to 8 typically supported)
    #[builder(into)]
    pub color_attachments: Vec<Handle<Texture>>,
    /// Optional depth/stencil texture for depth testing and stencil operations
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
