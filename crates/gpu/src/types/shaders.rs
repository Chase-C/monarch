use bitflags::bitflags;
use thiserror::Error;

use crate::types::{
    primitives::Rgba,
    rendering::{BlendFactor, BlendOp, CompareOp, FrontFace, ImageFormat, PolygonMode, PrimitiveTopology, StencilOp},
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

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ShaderDescError {
    #[error("{pipeline:?} pipeline is missing required {stage:?} shader stage")]
    MissingRequiredStage { pipeline: PipelineType, stage: ShaderStage },
    #[error("{pipeline:?} pipeline cannot include {stage:?} shader stage")]
    InvalidStage { pipeline: PipelineType, stage: ShaderStage },
    #[error("compute pipeline must have exactly one compute shader stage")]
    InvalidComputeStageSet,
    #[error("{pipeline:?} pipeline must have graphics state")]
    MissingGraphicsState { pipeline: PipelineType },
    #[error("compute pipeline cannot have graphics state")]
    UnexpectedGraphicsState,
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
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderDesc<'a> {
    /// Optional name for debugging and profiling
    pub debug_name: Option<&'a str>,
    /// Type of pipeline (Graphics, Compute, or Mesh)
    pub pipeline_type: PipelineType,
    /// All shader stages for this pipeline
    pub stages: &'a [ShaderEntry<'a>],
    /// Rendering state (only used for Graphics and Mesh pipelines)
    pub graphics_state: Option<GraphicsStateDesc<'a>>,
}

impl Default for ShaderDesc<'_> {
    fn default() -> Self {
        Self {
            debug_name: None,
            pipeline_type: PipelineType::Graphics,
            stages: &[],
            graphics_state: None,
        }
    }
}

impl<'a> ShaderDesc<'a> {
    /// Validates that the pipeline stages match the pipeline type requirements.
    ///
    /// Returns an error if the stage combination is invalid for the pipeline type.
    pub fn validate(&self) -> Result<(), ShaderDescError> {
        let stages: std::collections::HashSet<ShaderStage> = self.stages.iter().map(|stage| stage.stage).collect();

        match self.pipeline_type {
            PipelineType::Graphics => {
                require_stage(self.pipeline_type, &stages, ShaderStage::Vertex)?;
                require_stage(self.pipeline_type, &stages, ShaderStage::Fragment)?;
                reject_stage(self.pipeline_type, &stages, ShaderStage::Compute)?;
                reject_stage(self.pipeline_type, &stages, ShaderStage::Mesh)?;
                reject_stage(self.pipeline_type, &stages, ShaderStage::Task)?;
                if self.graphics_state.is_none() {
                    return Err(ShaderDescError::MissingGraphicsState {
                        pipeline: self.pipeline_type,
                    });
                }
            },
            PipelineType::Compute => {
                if stages.len() != 1 || !stages.contains(&ShaderStage::Compute) {
                    return Err(ShaderDescError::InvalidComputeStageSet);
                }
                if self.graphics_state.is_some() {
                    return Err(ShaderDescError::UnexpectedGraphicsState);
                }
            },
            PipelineType::Mesh => {
                require_stage(self.pipeline_type, &stages, ShaderStage::Mesh)?;
                require_stage(self.pipeline_type, &stages, ShaderStage::Fragment)?;
                reject_stage(self.pipeline_type, &stages, ShaderStage::Vertex)?;
                reject_stage(self.pipeline_type, &stages, ShaderStage::Compute)?;
                if self.graphics_state.is_none() {
                    return Err(ShaderDescError::MissingGraphicsState {
                        pipeline: self.pipeline_type,
                    });
                }
            },
        }

        Ok(())
    }
}

fn require_stage(
    pipeline: PipelineType,
    stages: &std::collections::HashSet<ShaderStage>,
    stage: ShaderStage,
) -> Result<(), ShaderDescError> {
    if stages.contains(&stage) {
        Ok(())
    } else {
        Err(ShaderDescError::MissingRequiredStage { pipeline, stage })
    }
}

fn reject_stage(
    pipeline: PipelineType,
    stages: &std::collections::HashSet<ShaderStage>,
    stage: ShaderStage,
) -> Result<(), ShaderDescError> {
    if stages.contains(&stage) {
        Err(ShaderDescError::InvalidStage { pipeline, stage })
    } else {
        Ok(())
    }
}

/// Complete graphics pipeline state configuration.
///
/// Defines all rendering settings including depth testing, blending,
/// vertex layout, and output formats. Used by graphics and mesh pipelines.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphicsStateDesc<'b> {
    /// Depth buffer testing configuration (z-buffering)
    pub depth_test: Option<DepthTest>,
    /// Stencil buffer testing for complex masking operations
    pub stencil_test: Option<StencilTest>,
    /// Color blending configuration for transparency and effects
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
    /// Render target color formats (swapchain format for final output)
    pub color_formats: &'b [ImageFormat],
    /// Depth/stencil buffer format (None disables depth testing)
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
            color_formats: &[],
            depth_stencil_format: None,
        }
    }
}

/// Individual shader entry point and bytecode.
///
/// Contains the compiled SPIR-V bytecode, entry function name,
/// and stage information for a single pipeline stage.
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderEntry<'a> {
    /// Which pipeline stage this shader represents
    pub stage: ShaderStage,
    /// Compiled SPIR-V shader bytecode (from .spv files)
    pub byte_code: &'a [u8],
    /// Function name to execute (typically "main")
    pub entry_point: &'a str,
}

impl Default for ShaderEntry<'_> {
    fn default() -> Self {
        Self {
            stage: ShaderStage::Vertex,
            byte_code: &[],
            entry_point: "main",
        }
    }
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
#[derive(Debug, Clone, Copy, PartialEq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlendState<'a> {
    /// Per-attachment blend settings (None = no blending for that target)
    pub attachments: &'a [Option<BlendAttachment>],
    /// Constant color value for blend operations that use it
    pub constant_color: Option<Rgba<f32>>,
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
        Self { min: 0.0, max: 1.0 }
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
