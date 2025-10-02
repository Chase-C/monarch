use bitflags::bitflags;

use crate::types::{
    primitives::Rgba,
    rendering::{
        ImageFormat, InputRate, PrimitiveTopology, FrontFace, PolygonMode,
        CompareOp, StencilOp, BlendFactor, BlendOp,
    },
    resources::{Handle, BindGroupLayout},
};

/// Type of pipeline that defines the overall structure and capabilities.
///
/// Each pipeline type has different shader stage requirements and
/// rendering capabilities for different use cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PipelineType {
    /// Traditional graphics pipeline with vertex and fragment shaders
    Graphics,
    /// Compute pipeline for general-purpose parallel processing
    Compute,
    /// Modern mesh pipeline with programmable primitive generation
    Mesh,
}

/// Types of resources that can be bound to shaders through bind groups.
///
/// Each binding type corresponds to different GPU resources like buffers, textures,
/// and samplers that shaders can access during execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindingType {
    /// Standalone texture sampler with filtering and addressing modes
    Sampler,
    /// Texture and sampler combined into a single binding (most common for sampling)
    CombinedImageSampler,
    /// Read-only texture that can be sampled in shaders
    SampledImage,
    /// Read-write texture for compute shaders and image operations
    StorageImage,
    /// Buffer with formatted data accessible as texel array (uniform)
    UniformTexelBuffer,
    /// Buffer with formatted data accessible as texel array (read-write)
    StorageTexelBuffer,
    /// Small, frequently updated buffer for shader constants
    UniformBuffer,
    /// Large buffer for compute operations and vertex data
    StorageBuffer,
    /// Input from previous render pass (deferred rendering)
    InputAttachment,
}

bitflags! {
    /// Shader pipeline stages where resources can be accessed.
    ///
    /// Used to specify which stages of the graphics or compute pipeline
    /// can access specific resources through bind groups.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ShaderStage: u32 {
        /// Vertex processing stage (geometry transformation)
        const Vertex   = 0x1;
        /// Fragment/pixel processing stage (per-pixel operations)
        const Fragment = 0x2;
        /// Compute stage (general-purpose parallel computing)
        const Compute  = 0x4;
        /// Task stage (workgroup generation for mesh shaders)
        const Task     = 0x8;
        /// Mesh stage (primitive generation and processing)
        const Mesh     = 0x10;
        /// Combined vertex and fragment stages (traditional graphics)
        const Graphics = 0x3;
        /// All supported shader stages
        const All      = 0x1F;
    }
}

/// Complete description of a pipeline and its associated state.
///
/// Unified descriptor that can represent graphics, compute, or mesh pipelines
/// with their shader stages, resource bindings, and rendering configuration.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct PipelineDesc<'a> {
    /// Optional name for debugging and profiling
    #[builder(into)]
    pub debug_name: Option<String>,
    /// Type of pipeline (Graphics, Compute, or Mesh)
    pub pipeline_type: PipelineType,
    /// All shader stages for this pipeline
    #[builder(into)]
    pub stages: Vec<ShaderEntry>,
    /// Resource layouts that shaders can access (textures, buffers, etc.)
    #[builder(into)]
    pub bind_groups: Vec<Handle<BindGroupLayout>>,
    /// Rendering state (only used for Graphics and Mesh pipelines)
    #[builder(into)]
    pub graphics_state: Option<GraphicsStateDesc<'a>>,
}

impl Default for PipelineDesc<'_> {
    fn default() -> Self {
        Self {
            debug_name: None,
            pipeline_type: PipelineType::Graphics,
            stages: Vec::new(),
            bind_groups: Vec::new(),
            graphics_state: None,
        }
    }
}

impl<'a> PipelineDesc<'a> {
    /// Validates that the pipeline stages match the pipeline type requirements.
    ///
    /// Returns an error if the stage combination is invalid for the pipeline type.
    pub fn validate(&self) -> Result<(), String> {
        let stages: std::collections::HashSet<ShaderStage> = self.stages.iter()
            .map(|stage| stage.stage)
            .collect();

        match self.pipeline_type {
            PipelineType::Graphics => {
                if !stages.contains(&ShaderStage::Vertex) {
                    return Err("Graphics pipeline must have a vertex shader".to_string());
                }
                if !stages.contains(&ShaderStage::Fragment) {
                    return Err("Graphics pipeline must have a fragment shader".to_string());
                }
                if stages.contains(&ShaderStage::Compute) {
                    return Err("Graphics pipeline cannot have compute shaders".to_string());
                }
                if stages.contains(&ShaderStage::Mesh) || stages.contains(&ShaderStage::Task) {
                    return Err("Graphics pipeline cannot have mesh or task shaders".to_string());
                }
                if self.graphics_state.is_none() {
                    return Err("Graphics pipeline must have graphics state".to_string());
                }
            }
            PipelineType::Compute => {
                if stages.len() != 1 || !stages.contains(&ShaderStage::Compute) {
                    return Err("Compute pipeline must have exactly one compute shader".to_string());
                }
                if self.graphics_state.is_some() {
                    return Err("Compute pipeline cannot have graphics state".to_string());
                }
            }
            PipelineType::Mesh => {
                if !stages.contains(&ShaderStage::Mesh) {
                    return Err("Mesh pipeline must have a mesh shader".to_string());
                }
                if !stages.contains(&ShaderStage::Fragment) {
                    return Err("Mesh pipeline must have a fragment shader".to_string());
                }
                if stages.contains(&ShaderStage::Vertex) {
                    return Err("Mesh pipeline cannot have vertex shaders".to_string());
                }
                if stages.contains(&ShaderStage::Compute) {
                    return Err("Mesh pipeline cannot have compute shaders".to_string());
                }
                if self.graphics_state.is_none() {
                    return Err("Mesh pipeline must have graphics state".to_string());
                }
            }
        }

        Ok(())
    }
}

impl PipelineDesc<'static> {
    /// Creates a new graphics pipeline descriptor with the given vertex and fragment shaders.
    pub fn graphics(
        vertex_shader: ShaderEntry,
        fragment_shader: ShaderEntry,
    ) -> PipelineDesc<'static> {
        Self {
            debug_name: None,
            pipeline_type: PipelineType::Graphics,
            stages: vec![vertex_shader, fragment_shader],
            bind_groups: Vec::new(),
            graphics_state: Some(GraphicsStateDesc::default()),
        }
    }

    /// Creates a new compute pipeline descriptor with the given compute shader.
    pub fn compute(
        compute_shader: ShaderEntry,
    ) -> PipelineDesc<'static> {
        Self {
            debug_name: None,
            pipeline_type: PipelineType::Compute,
            stages: vec![compute_shader],
            bind_groups: Vec::new(),
            graphics_state: None,
        }
    }

    /// Creates a new mesh pipeline descriptor with the given shaders.
    pub fn mesh(
        mesh_shader: ShaderEntry,
        fragment_shader: ShaderEntry,
        task_shader: Option<ShaderEntry>,
    ) -> PipelineDesc<'static> {
        let mut stages = vec![mesh_shader, fragment_shader];
        if let Some(task) = task_shader {
            stages.push(task);
        }

        Self {
            debug_name: None,
            pipeline_type: PipelineType::Mesh,
            stages,
            bind_groups: Vec::new(),
            graphics_state: Some(GraphicsStateDesc::default()),
        }
    }
}

/// Complete graphics pipeline state configuration.
///
/// Defines all rendering settings including depth testing, blending,
/// vertex layout, and output formats. Used by graphics and mesh pipelines.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct GraphicsStateDesc<'b> {
    /// Depth buffer testing configuration (z-buffering)
    #[builder(into)]
    pub depth_test: Option<DepthTest>,
    /// Stencil buffer testing for complex masking operations
    #[builder(into)]
    pub stencil_test: Option<StencilTest>,
    /// Color blending configuration for transparency and effects
    #[builder(into)]
    pub blend_state: Option<BlendState<'static>>,
    /// How vertices are assembled into primitives (triangles, lines, points)
    pub primitive_topology: PrimitiveTopology,
    /// Whether to cull back-facing triangles for performance
    pub enable_cull: bool,
    /// Winding order that defines front-facing triangles
    pub front_face: FrontFace,
    /// Line thickness for wireframe and line rendering (usually 1.0)
    pub line_width: f32,
    /// How to fill polygons (solid, wireframe, points)
    pub polygon_mode: PolygonMode,
    /// Vertex buffer layout definitions for input data
    #[builder(into)]
    pub buffer_bindings: Vec<BufferBinding<'b>>,
    /// Render target color formats (swapchain format for final output)
    #[builder(into)]
    pub color_formats: Vec<ImageFormat>,
    /// Depth/stencil buffer format (None disables depth testing)
    #[builder(into)]
    pub depth_stencil_format: Option<ImageFormat>,
}

impl Default for GraphicsStateDesc<'_> {
    fn default() -> Self {
        Self {
            depth_test: None,
            stencil_test: None,
            blend_state: None,
            primitive_topology: PrimitiveTopology::TriangleList,
            enable_cull: false,
            front_face: FrontFace::Clockwise,
            line_width: 1.0,
            polygon_mode: PolygonMode::Fill,
            buffer_bindings: Vec::new(),
            color_formats: Vec::new(),
            depth_stencil_format: None,
        }
    }
}

/// Individual shader entry point and bytecode.
///
/// Contains the compiled SPIR-V bytecode, entry function name,
/// and stage information for a single pipeline stage.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct ShaderEntry {
    /// Which pipeline stage this shader represents
    pub stage: ShaderStage,
    /// Compiled SPIR-V shader bytecode (from .spv files)
    #[builder(into)]
    pub byte_code: Vec<u8>,
    /// Function name to execute (typically "main")
    #[builder(into)]
    pub entry_point: String,
}

impl Default for ShaderEntry {
    fn default() -> Self {
        Self {
            stage: ShaderStage::Vertex,
            byte_code: Vec::new(),
            entry_point: "main".to_string(),
        }
    }
}

/// Single vertex attribute within a buffer binding.
///
/// Describes how to interpret raw vertex data as typed values
/// (positions, colors, normals, etc.) for shader input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BufferAttributes {
    /// Byte offset within vertex structure (use offset_of! macro)
    pub offset: u32,
    /// Data format and size (R32G32B32Float for vec3, etc.)
    pub format: ImageFormat,
}

/// Vertex buffer layout describing the structure of vertex data.
///
/// Defines how vertex buffers are interpreted, including the size
/// of each vertex and what attributes it contains.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BufferBinding<'a> {
    /// Size of each vertex in bytes (std::mem::size_of::<Vertex>())
    pub stride: u32,
    /// Individual attributes within each vertex (position, color, etc.)
    #[builder(into)]
    pub attributes: &'a [BufferAttributes],
    /// Whether data advances per vertex or per instance
    pub input_rate: InputRate,
}

/// Depth bias configuration for reducing z-fighting artifacts.
///
/// Adds small offsets to depth values to prevent rendering issues
/// when surfaces are very close together (shadow mapping, decals).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBias {
    /// Fixed offset added to all depth values
    pub constant_factor: f32,
    /// Maximum depth bias value (prevents extreme offsets)
    pub clamp: f32,
    /// Slope-dependent bias scaling factor
    pub slope_factor: f32,
}

/// Depth bounds testing range for early depth rejection.
///
/// Pixels outside this depth range are discarded before fragment shading,
/// providing performance optimization for certain rendering techniques.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBounds {
    /// Minimum depth value for bounds testing (0.0 to 1.0)
    pub min: f32,
    /// Maximum depth value for bounds testing (0.0 to 1.0)
    pub max: f32,
}

/// Depth buffer testing configuration for 3D rendering.
///
/// Controls how pixel depth values are compared against the depth buffer
/// to determine visibility. Essential for proper 3D object ordering.
#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DepthTest {
    /// Comparison function (Less for standard z-buffering)
    pub compare: CompareOp,
    /// Whether to update depth buffer with new values
    pub write: bool,
    /// Optional depth bounds testing for performance
    pub bounds: Option<DepthBounds>,
    /// Optional depth bias to reduce z-fighting artifacts
    pub bias: Option<DepthBias>,
    /// Whether to clamp depth values to [0.0, 1.0] range
    pub clamp: bool,
}

/// Stencil operation configuration for one face direction.
///
/// Defines how the stencil buffer is updated based on stencil and depth test results.
/// Used for complex masking, shadow volumes, and multi-pass rendering techniques.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StencilOpDesc {
    /// Comparison function for stencil test
    pub compare: CompareOp,
    /// Operation when stencil test fails
    pub fail: StencilOp,
    /// Operation when both stencil and depth tests pass
    pub pass: StencilOp,
    /// Operation when stencil passes but depth test fails
    pub depth_fail: StencilOp,
    /// Mask applied to stencil values before comparison
    pub compare_mask: u32,
    /// Mask applied when writing to stencil buffer
    pub write_mask: u32,
    /// Reference value for stencil comparison
    pub reference: u32,
}

/// Complete stencil buffer testing configuration.
///
/// Provides separate stencil operations for front-facing and back-facing triangles,
/// enabling sophisticated masking and multi-pass rendering effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, monarch_builder_macro::ChainableBuilder)]
pub struct StencilTest {
    /// Stencil operations for front-facing triangles
    pub front: StencilOpDesc,
    /// Stencil operations for back-facing triangles
    pub back: StencilOpDesc,
}

/// Color blending configuration for a single render target.
///
/// Controls how new pixel colors are combined with existing framebuffer colors,
/// enabling transparency, additive effects, and other visual blending modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendAttachment {
    /// Scaling factor for source color (new pixel)
    pub src_color_factor: BlendFactor,
    /// Scaling factor for destination color (existing framebuffer)
    pub dst_color_factor: BlendFactor,
    /// How to combine scaled source and destination colors
    pub color_op: BlendOp,
    /// Scaling factor for source alpha component
    pub src_alpha_factor: BlendFactor,
    /// Scaling factor for destination alpha component
    pub dst_alpha_factor: BlendFactor,
    /// How to combine scaled source and destination alpha
    pub alpha_op: BlendOp,
    /// Which color channels to write (RGBA = 0xF)
    pub color_write_mask: u8,
}

/// Complete blending state for all render targets.
///
/// Manages color blending across multiple render targets with optional
/// constant color values for advanced blending modes.
#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct BlendState<'a> {
    /// Per-attachment blend settings (None = no blending for that target)
    #[builder(into)]
    pub attachments: &'a [Option<BlendAttachment>],
    /// Constant color value for blend operations that use it
    pub constant_color: Option<Rgba<f32>>,
}

/// Layout specification for a single resource binding in a bind group.
///
/// Describes what type of resource (buffer, texture, sampler) can be bound
/// at a specific binding point and which shader stages can access it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BindingLayout {
    /// Type of resource that can be bound (buffer, texture, etc.)
    pub binding_type: BindingType,
    /// Number of resources in this binding (1 for single, >1 for arrays)
    pub count: u32,
    /// Which shader stages can access this binding
    pub shader_stage: ShaderStage,
}

/// Complete layout description for a bind group.
///
/// Defines all resource bindings that shaders expect to access,
/// enabling validation and optimization of resource access patterns.
#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BindGroupLayoutDesc<'a> {
    /// Fixed resource bindings with known sizes
    pub bindings: &'a [BindingLayout],
    /// Optional variable-sized binding (for arrays with runtime size)
    pub variable_binding: Option<BindingLayout>,
}

impl Default for BufferAttributes {
    fn default() -> Self {
        Self {
            offset: 0,
            format: ImageFormat::R8G8B8A8Unorm,
        }
    }
}

impl Default for BufferBinding<'_> {
    fn default() -> Self {
        Self {
            stride: 0,
            attributes: &[],
            input_rate: InputRate::Vertex,
        }
    }
}

impl Default for DepthBias {
    fn default() -> Self {
        Self {
            constant_factor: 0.0,
            clamp: 0.0,
            slope_factor: 0.0,
        }
    }
}

impl Default for DepthBounds {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 1.0,
        }
    }
}

impl Default for DepthTest {
    fn default() -> Self {
        Self {
            compare: CompareOp::Less,
            write: true,
            bounds: None,
            bias: None,
            clamp: false,
        }
    }
}

impl Default for StencilOpDesc {
    fn default() -> Self {
        Self {
            compare: CompareOp::Always,
            fail: StencilOp::Keep,
            pass: StencilOp::Keep,
            depth_fail: StencilOp::Keep,
            compare_mask: 0xFF,
            write_mask: 0xFF,
            reference: 0,
        }
    }
}

impl Default for StencilTest {
    fn default() -> Self {
        Self {
            front: StencilOpDesc::default(),
            back: StencilOpDesc::default(),
        }
    }
}

impl Default for BlendAttachment {
    fn default() -> Self {
        Self {
            src_color_factor: BlendFactor::One,
            dst_color_factor: BlendFactor::Zero,
            color_op: BlendOp::Add,
            src_alpha_factor: BlendFactor::One,
            dst_alpha_factor: BlendFactor::Zero,
            alpha_op: BlendOp::Add,
            color_write_mask: 0xF, // All channels
        }
    }
}

impl Default for BlendState<'_> {
    fn default() -> Self {
        Self {
            attachments: &[],
            constant_color: None,
        }
    }
}

impl Default for BindingLayout {
    fn default() -> Self {
        Self {
            binding_type: BindingType::UniformBuffer,
            count: 1,
            shader_stage: ShaderStage::All,
        }
    }
}

impl Default for BindGroupLayoutDesc<'_> {
    fn default() -> Self {
        Self {
            bindings: &[],
            variable_binding: None,
        }
    }
}
