use bitflags::bitflags;

use crate::types::{
    primitives::Rgba,
    rendering::{
        ImageFormat, InputRate, PrimitiveTopology, FrontFace, PolygonMode, 
        CompareOp, StencilOp, BlendFactor, BlendOp,
    },
    resources::{Handle, BindGroupLayout},
};

// Shader binding types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ShaderStage: u32 {
        const Vertex   = 0x1;
        const Fragment = 0x2;
        const Compute  = 0x4;
        const Task     = 0x8;
        const Mesh     = 0x10;
        const Graphics = 0x3;
        const All      = 0x1F;
    }
}

// Shader descriptors and pipeline state
#[derive(Debug, Clone, PartialEq)]
pub enum ShaderDesc {
    Graphics {
        debug_name: Option<String>,
        vertex_shader: ShaderEntry,
        fragment_shader: ShaderEntry,
        bind_groups: Vec<Handle<BindGroupLayout>>,
        graphics_state: GraphicsStateDesc,
    },
    Compute {
        debug_name: Option<String>,
        compute_shader: ShaderEntry,
        bind_groups: Vec<Handle<BindGroupLayout>>,
    },
    Mesh {
        debug_name: Option<String>,
        task_shader: Option<ShaderEntry>, // Task shaders are optional
        mesh_shader: ShaderEntry,
        fragment_shader: ShaderEntry,
        bind_groups: Vec<Handle<BindGroupLayout>>,
        graphics_state: GraphicsStateDesc,
    },
}

impl Default for ShaderDesc {
    fn default() -> Self {
        Self::Graphics {
            debug_name: None,
            vertex_shader: ShaderEntry::default(),
            fragment_shader: ShaderEntry::default(),
            bind_groups: Vec::new(),
            graphics_state: GraphicsStateDesc::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct GraphicsStateDesc {
    pub depth_test: Option<DepthTest>,
    pub stencil_test: Option<StencilTest>,
    pub blend_state: Option<BlendState>,
    pub primitive_topology: PrimitiveTopology,
    pub enable_cull: bool,
    pub front_face: FrontFace,
    pub line_width: f32,
    pub polygon_mode: PolygonMode,
    #[builder(into)]
    pub buffer_bindings: Vec<BufferBinding>,
    #[builder(into)]
    pub color_formats: Vec<ImageFormat>,
    pub depth_stencil_format: Option<ImageFormat>,
}

impl Default for GraphicsStateDesc {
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

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct ShaderEntry {
    #[builder(into)]
    pub byte_code: Vec<u8>,
    #[builder(into)]
    pub entry_point: String,
}

impl Default for ShaderEntry {
    fn default() -> Self {
        Self {
            byte_code: Vec::new(),
            entry_point: "main".to_string(),
        }
    }
}

// Buffer binding and vertex attributes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BufferAttributes {
    pub offset: u32,
    pub format: ImageFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BufferBinding {
    pub stride: u32,
    #[builder(into)]
    pub attributes: Vec<BufferAttributes>,
    pub input_rate: InputRate,
}

// Depth testing
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBias {
    pub constant_factor: f32,
    pub clamp: f32,
    pub slope_factor: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBounds {
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct DepthTest {
    pub compare: CompareOp,
    pub write: bool,
    pub bounds: Option<DepthBounds>,
    pub bias: Option<DepthBias>,
    pub clamp: bool,
}

// Stencil testing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StencilOpDesc {
    pub compare: CompareOp,
    pub fail: StencilOp,
    pub pass: StencilOp,
    pub depth_fail: StencilOp,
    pub compare_mask: u32,
    pub write_mask: u32,
    pub reference: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, monarch_builder_macro::ChainableBuilder)]
pub struct StencilTest {
    pub front: StencilOpDesc,
    pub back: StencilOpDesc,
}

// Blending
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendAttachment {
    pub src_color_factor: BlendFactor,
    pub dst_color_factor: BlendFactor,
    pub color_op: BlendOp,
    pub src_alpha_factor: BlendFactor,
    pub dst_alpha_factor: BlendFactor,
    pub alpha_op: BlendOp,
    pub color_write_mask: u8,
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct BlendState {
    #[builder(into)]
    pub attachments: Vec<Option<BlendAttachment>>,
    pub constant_color: Option<Rgba<f32>>,
}

// Bind group layouts
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BindingLayout {
    pub binding_type: BindingType,
    pub count: u32,
    pub shader_stage: ShaderStage,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, monarch_builder_macro::ChainableBuilder)]
pub struct BindGroupLayoutDesc {
    #[builder(into)]
    pub bindings: Vec<BindingLayout>,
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

impl Default for BufferBinding {
    fn default() -> Self {
        Self {
            stride: 0,
            attributes: Vec::new(),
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

impl Default for BlendState {
    fn default() -> Self {
        Self {
            attachments: Vec::new(),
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

impl Default for BindGroupLayoutDesc {
    fn default() -> Self {
        Self {
            bindings: Vec::new(),
            variable_binding: None,
        }
    }
}