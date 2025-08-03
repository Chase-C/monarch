use raw_window_handle::RawDisplayHandle;

use crate::{
    Api,
    allocate::types::MemoryLocation,
    monarch::Swapchain,
    types::{primitives::*, resources::*},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    Buffer(Handle<Buffer>),
    Texture(Handle<Texture>),
}

pub struct BeginFrameDesc<T: Swapchain> {
    pub swapchain: Option<T>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceDetails {
    pub device_name: String,
    pub device_type: DeviceType,
    pub device_id: DeviceId,
    pub vendor_id: VendorId,

    pub supports_graphics: bool,
    pub supports_compute: bool,
    pub supports_transfer: bool,
    pub supports_sparse_binding: bool,

    pub surface_details: Option<SurfaceDetails>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatcherDesc {
    pub capabilities: DispatchCapabilities,
    pub priority: Priority,
}

/// Preference level for enabling Vulkan extensions during device creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionPreference {
    /// Do not enable this extension.
    Disabled,
    /// Try to enable this extension, but continue device creation if it's unavailable.
    Optional,
    /// Require this extension - fail device creation if it's not available.
    Required,
}

/// Configuration for optional Vulkan extensions during device creation.
/// 
/// Extensions can be configured with different preference levels:
/// - `Disabled`: Do not enable the extension
/// - `Optional`: Try to enable if available, continue without it if not
/// - `Required`: Fail device creation if the extension is not available
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalExtensions {
    /// Mesh shader extension preference (VK_EXT_mesh_shader).
    /// Defaults to Optional - will try to enable mesh shaders.
    pub mesh_shaders: ExtensionPreference,
}

/// Runtime capabilities indicating which optional extensions are actually enabled.
/// 
/// This structure is populated during device creation based on hardware availability
/// and the requested optional extensions configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCapabilities {
    /// Whether mesh shaders are available and enabled.
    pub mesh_shaders: bool,
}

/// Configuration for creating a graphics device.
/// 
/// This struct consolidates all parameters needed for device creation,
/// providing a cleaner API with sensible defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCreateDesc {
    /// ID of the physical device to use for creating the logical device.
    pub device_id: DeviceId,
    /// Descriptors of command dispatchers to create with the device.
    pub dispatcher_descs: Vec<DispatcherDesc>,
    /// Configuration for optional Vulkan extensions.
    pub optional_extensions: OptionalExtensions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererCreateDesc<'a> {
    pub application_name: &'a str,
    pub application_version: u32,
    pub raw_display_handle: Option<RawDisplayHandle>,
    pub enable_validation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceDetails {
    pub present_indices: Vec<u32>,
    pub supported_formats: Vec<ImageFormat>,
    pub supported_usages: Vec<ImageUsage>,
    pub present_modes: Vec<PresentMode>,
    pub min_image_count: u32,
    pub max_image_count: u32,
    pub min_extent: Extent2D<u32>,
    pub max_extent: Extent2D<u32>,
    pub current_extent: Extent2D<u32>,
}

pub struct SwapchainCreateDesc<A: Api> {
    pub resource_manager: A::ResourceManager,
    pub surface: A::Surface,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub present_mode: PresentMode,
    pub image_count: u32,
    pub extent: Extent2D<u32>,
    pub old_swapchain: Option<A::Swapchain>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorTarget {
    pub load_op: LoadOp,
    pub store_op: StoreOp,
    pub next_usage: TextureLayout,
    pub clear_color: Rgba<f32>,
    pub texture: Handle<Texture>,
}

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
pub struct SubpassDesc {
    pub depth_target: bool,
    pub depth_input: bool,
    pub color_targets: Vec<usize>,
    pub color_inputs: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct SamplerDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub mag_filter: Filter,
    pub min_filter: Filter,
    pub wrap_mode: WrapMode,
    pub compare_op: Option<CompareOp>,
    pub enable_anisotropy: bool,
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct TextureDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub dimensions: [u32; 3],
    pub mip_levels: u32,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub sampler: Option<SamplerDesc>,
}

#[derive(Debug, Clone, PartialEq, monarch_builder_macro::ChainableBuilder)]
pub struct BufferDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub size: usize,
    pub usage: BufferUsage,
    pub location: MemoryLocation,
    //pub default_data: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemaphoreDesc {
    pub debug_name: Option<String>,
    pub initial_value: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSubresourceLayers {
    pub aspect_mask: ImageAspect,
    pub mip_level: u32,
    pub layer_range: Range<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureCopyRegion {
    pub buffer_offset: u64,
    pub buffer_row_length: u32,
    pub buffer_image_height: u32,
    pub image_subresource: ImageSubresourceLayers,
    pub image_extent: Extent3D<u32>,
    pub image_offset: Extent3D<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureUploadDesc {
    pub texture: Handle<Texture>,
    pub buffer: Handle<Buffer>,
    pub regions: Vec<TextureCopyRegion>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindingLayout {
    pub binding_type: BindingType,
    pub count: u32,
    pub shader_stage: ShaderStage,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BindGroupLayoutDesc {
    pub bindings: Vec<BindingLayout>,
    pub variable_binding: Option<BindingLayout>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BindGroupDesc {
    pub layout: Handle<BindGroupLayout>,
    pub bindings: Vec<Binding>,
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct GraphicsStateDesc {
    pub depth_test: Option<DepthTest>,
    pub stencil_test: Option<StencilTest>,
    pub blend_state: Option<BlendState>,
    pub primitive_topology: PrimitiveTopology,
    pub enable_cull: bool,
    pub front_face: FrontFace,
    pub line_width: f32,
    pub polygon_mode: PolygonMode,
    pub buffer_bindings: Vec<BufferBinding>,
    pub color_formats: Vec<ImageFormat>,
    pub depth_stencil_format: Option<ImageFormat>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShaderEntry {
    pub byte_code: Vec<u8>,
    pub entry_point: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferAttributes {
    pub offset: u32,
    pub format: ImageFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BufferBinding {
    pub stride: u32,
    pub attributes: Vec<BufferAttributes>,
    pub input_rate: InputRate,
}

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthTest {
    pub compare: CompareOp,
    pub write: bool,
    pub bounds: Option<DepthBounds>,
    pub bias: Option<DepthBias>,
    pub clamp: bool,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StencilTest {
    pub front: StencilOpDesc,
    pub back: StencilOpDesc,
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct BlendState {
    pub attachments: Vec<Option<BlendAttachment>>,
    pub constant_color: Option<Rgba<f32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DrawDesc {
    Graphics {
        shader: Handle<Shader>,
        triangles: u32,
        vertex_offset: u32,
        index_offset: u32,
        vertex_buffer: Option<Handle<Buffer>>,
        index_buffer: Option<Handle<Buffer>>,
        bind_groups: Vec<Handle<BindGroup>>,
    },
    Mesh {
        shader: Handle<Shader>,
        workgroups: [u32; 3],
        bind_groups: Vec<Handle<BindGroup>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComputeDispatchDesc {
    pub shader: Handle<Shader>,
    pub workgroups: [u32; 3],
    pub bind_groups: Vec<Handle<BindGroup>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub bounds: Rect2D<f32, f32>,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawArea {
    pub draw_count: u32,
    pub bounds: Option<Rect2D<i32, u32>>,
    pub viewport: Option<Viewport>,
    pub scissor: Option<Rect2D<i32, u32>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PassRendererDesc {
    pub draw_area: DrawArea,
    pub color_attachments: Vec<Handle<Texture>>,
    pub depth_stencil_attachment: Option<Handle<Texture>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSubresourceRange {
    pub aspect_mask: ImageAspect,
    pub mip_range: Option<Range<usize>>,
    pub layer_range: Option<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BarrierType {
    Global,
    Buffer {
        buffer: Handle<Buffer>,
        range: Option<Range<usize>>,
        src_dispatcher: Option<DispatcherTag>,
        dst_dispatcher: Option<DispatcherTag>,
    },
    Image {
        texture: Handle<Texture>,
        subresource_range: ImageSubresourceRange,
        src_dispatcher: Option<DispatcherTag>,
        dst_dispatcher: Option<DispatcherTag>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BarrierDesc {
    pub barrier_type: BarrierType,
    pub src_dependency: Option<BarrierDependency>,
    pub dst_dependency: Option<BarrierDependency>,
    pub semaphore: Option<Handle<Semaphore>>,
}
