//! Top-level renderer context wrapping GPU components.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use monarch_gpu::{
    Api, BindGroup, BindGroupLayout, Buffer, Handle,
    traits::{Dispatcher, Renderer as GpuRenderer, ResourceManager, Swapchain},
    types::{
        commands::{BindGroupDesc, Binding},
        device::{DeviceCreateDesc, DispatchCapabilities, DispatcherDesc, RendererCreateDesc},
        presentation::{CommandBufferDesc, PresentMode, SwapchainCreateDesc},
        primitives::{DeviceType, Extent2D},
        rendering::{BufferUsage, ImageFormat},
        shaders::{BindGroupLayoutDesc, BindingLayout, BindingType, ShaderStage},
        BufferDesc, MemoryLocation,
    },
};

use crate::light::{CameraUniforms, LightArrayUniforms, ModelUniforms};

use crate::{
    error::{MaterialError, RenderError},
    frame::Frame,
    material::{Material, MaterialCompiler, MaterialDesc},
    mesh::{Mesh, MeshDesc, MeshError, MeshIndices, VertexFormat},
};

/// Trait for high-level renderer operations.
///
/// Provides the core rendering interface: frame management, resource access,
/// swapchain operations, and mesh creation.
pub trait Renderer {
    /// The GPU API implementation this renderer uses.
    type Api: Api;

    /// Begin a new frame for rendering.
    ///
    /// Returns a Frame that must be explicitly submitted via `frame.submit()`.
    fn begin_frame(&self) -> Result<Frame<'_, Self::Api>, RenderError>;

    /// Get the swapchain image format for pipeline creation.
    fn swapchain_format(&self) -> ImageFormat;

    /// Access the underlying resource manager for custom resource creation.
    fn resource_manager(&self) -> &<Self::Api as Api>::ResourceManager;

    /// Access the underlying resource manager mutably.
    fn resource_manager_mut(&mut self) -> &mut <Self::Api as Api>::ResourceManager;

    /// Recreate swapchain (e.g., on window resize).
    fn recreate_swapchain(&mut self, extent: Extent2D<u32>) -> Result<(), RenderError>;

    /// Access the underlying swapchain.
    fn swapchain(&self) -> &<Self::Api as Api>::Swapchain;

    /// Access the underlying dispatcher.
    fn dispatcher(&self) -> &<Self::Api as Api>::Dispatcher;

    /// Create a mesh from a descriptor.
    ///
    /// Allocates GPU buffers for vertex and optional index data, uploading the
    /// mesh data from the descriptor. The descriptor borrows vertex/index data
    /// which is copied directly to GPU memory.
    fn create_mesh<V: VertexFormat>(
        &mut self,
        desc: MeshDesc<'_, V>,
    ) -> Result<Mesh<V>, MeshError>;

    /// Create a compiled material from a descriptor.
    ///
    /// Compiles the material into GPU resources: shader pipeline, uniform buffer,
    /// and bind groups. The resulting material can be used with `RenderPass::draw_mesh`.
    fn create_material(&mut self, desc: &MaterialDesc) -> Result<Material, MaterialError>;
}

/// Default high-level renderer wrapping monarch-gpu components.
///
/// Owns all GPU resources and provides a simplified API for frame-based rendering.
/// Generic over the GPU Api implementation to support multiple backends.
///
/// # Example
///
/// ```ignore
/// use monarch_render::{DefaultRenderer, RendererDesc, Renderer};
/// use monarch_gpu::VulkanApi;
///
/// let renderer = DefaultRenderer::<VulkanApi>::new(RendererDesc {
///     application_name: "My Game",
///     window: &window,
///     extent: Extent2D { width: 1280, height: 720 },
///     ..Default::default()
/// })?;
///
/// loop {
///     let frame = renderer.begin_frame()?;
///     // ... record draw commands ...
///     frame.submit()?;
/// }
/// ```
pub struct DefaultRenderer<A: Api> {
    /// Underlying API renderer for device/surface management.
    renderer: A::Renderer,
    /// Resource manager for creating GPU resources.
    resource_manager: A::ResourceManager,
    /// Swapchain for presentation.
    swapchain: A::Swapchain,
    /// Primary dispatcher for graphics + present.
    dispatcher: A::Dispatcher,
    /// Surface for window presentation.
    surface: A::Surface,
    /// Material compiler for shader generation and caching.
    material_compiler: MaterialCompiler,

    // Uniform buffer management (set 2)
    /// Bind group layout for renderer uniforms (set 2).
    scene_bind_group_layout: Handle<BindGroupLayout>,
    /// Camera uniform buffer (binding 0: view-projection, camera position).
    camera_buffer: Handle<Buffer>,
    /// Light uniform buffer (binding 1: lights array).
    light_buffer: Handle<Buffer>,
    /// Model uniform buffer (binding 2: model matrix, normal matrix).
    model_buffer: Handle<Buffer>,
    /// Scene bind group containing all three buffers.
    scene_bind_group: Handle<BindGroup>,

    // GPU-driven rendering infrastructure
    /// Manager for indirect draw command buffers.
    indirect_manager: crate::gpu_driven::IndirectCommandManager,
    /// GPU frustum culling compute pass.
    culling_pass: crate::gpu_driven::FrustumCullingPass,
    /// Scene data buffer for GPU-driven rendering (double-buffered).
    scene_data_buffers: [Handle<Buffer>; 2],
    /// Transform buffer for per-instance model matrices (double-buffered).
    transform_buffers: [Handle<Buffer>; 2],
    /// Current frame index for GPU-driven buffers.
    gpu_frame_index: usize,
}

/// Configuration for creating a [`DefaultRenderer`].
#[derive(monarch_builder_macro::ChainableBuilder)]
pub struct RendererDesc<'a, W: HasWindowHandle + HasDisplayHandle> {
    /// Application name for driver identification.
    #[builder(into)]
    pub application_name: &'a str,
    /// Application version.
    pub application_version: u32,
    /// Window handle for surface creation.
    pub window: &'a W,
    /// Swapchain extent.
    pub extent: Extent2D<u32>,
    /// Number of swapchain images (default: 3).
    pub image_count: u32,
    /// Present mode preference.
    pub present_mode: PresentMode,
    /// Enable validation layers.
    pub enable_validation: bool,
}

impl<'a, W: HasWindowHandle + HasDisplayHandle> RendererDesc<'a, W> {
    /// Create a new RendererDesc with required parameters and sensible defaults.
    pub fn new(window: &'a W, extent: Extent2D<u32>) -> Self {
        Self {
            application_name: "Monarch Application",
            application_version: 1,
            window,
            extent,
            image_count: 3,
            present_mode: PresentMode::Fifo,
            enable_validation: cfg!(debug_assertions),
        }
    }
}

impl<A: Api> DefaultRenderer<A> {
    /// Create a new renderer from configuration.
    ///
    /// This handles all initialization:
    /// 1. Initialize the graphics API
    /// 2. Create a surface from the window
    /// 3. Enumerate devices and select the best one
    /// 4. Create a device with graphics + present capabilities
    /// 5. Create a swapchain for presentation
    pub fn new<W: HasWindowHandle + HasDisplayHandle>(
        desc: RendererDesc<'_, W>,
    ) -> Result<Self, RenderError> {
        // 1. Initialize the API
        let display_handle = desc
            .window
            .display_handle()
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        let renderer = A::initialize(
            RendererCreateDesc::default()
                .application_name(desc.application_name)
                .application_version(desc.application_version)
                .raw_display_handle(Some(display_handle.as_raw()))
                .enable_validation(desc.enable_validation),
        )
        .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // 2. Create surface
        let surface = renderer
            .create_surface(desc.window)
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // 3. Enumerate and select device
        let devices = renderer
            .enumerate_devices(Some(&surface))
            .map_err(|e| RenderError::DeviceCreationFailed(e.to_string()))?;

        let device_details = devices
            .iter()
            .find(|d| d.device_type == DeviceType::Discrete && d.supports_graphics)
            .or_else(|| devices.iter().find(|d| d.supports_graphics))
            .ok_or(RenderError::NoSuitableDevice)?;

        // 4. Create device with graphics + present dispatcher
        let device_resources = renderer
            .create_device(
                DeviceCreateDesc::default()
                    .device_id(device_details.device_id)
                    .dispatcher_descs(&[DispatcherDesc::default()
                        .capabilities(DispatchCapabilities::Graphics | DispatchCapabilities::Present)]),
            )
            .map_err(|e| RenderError::DeviceCreationFailed(e.to_string()))?;

        let mut resource_manager = device_resources.resource_manager;
        let dispatcher = device_resources
            .dispatchers
            .into_iter()
            .next()
            .ok_or_else(|| RenderError::DeviceCreationFailed("No dispatcher created".into()))?;

        // 5. Create swapchain
        let swapchain = renderer
            .create_swapchain(
                SwapchainCreateDesc::new(resource_manager.clone(), surface.clone())
                    .image_count(desc.image_count)
                    .present_mode(desc.present_mode)
                    .extent(desc.extent),
            )
            .map_err(|e| RenderError::SwapchainCreationFailed(e.to_string()))?;

        let material_compiler = MaterialCompiler::new()
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Create bind group layout (set 2)
        // binding 0: CameraUniforms (vertex + fragment for view-proj and camera pos)
        // binding 1: LightArrayUniforms (fragment only for lighting)
        // binding 2: ModelUniforms (vertex + fragment for model and normal matrices)
        let scene_bind_group_layout = resource_manager
            .create_bind_group_layout(
                &BindGroupLayoutDesc::default().bindings(&[
                    // Camera uniforms: view-projection and camera position
                    BindingLayout::default()
                        .binding_type(BindingType::UniformBuffer)
                        .count(1)
                        .shader_stage(ShaderStage::Vertex | ShaderStage::Fragment),
                    // Light uniforms: light array
                    BindingLayout::default()
                        .binding_type(BindingType::UniformBuffer)
                        .count(1)
                        .shader_stage(ShaderStage::Fragment),
                    // Model uniforms: model and normal matrices
                    BindingLayout::default()
                        .binding_type(BindingType::UniformBuffer)
                        .count(1)
                        .shader_stage(ShaderStage::Vertex | ShaderStage::Fragment),
                ]),
            )
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Create camera uniform buffer (binding 0)
        let camera_buffer = resource_manager
            .create_buffer(
                &BufferDesc::default()
                    .debug_name("camera uniforms")
                    .size(CameraUniforms::size())
                    .usage(BufferUsage::Uniform)
                    .location(MemoryLocation::CpuToGpu),
            )
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Initialize camera buffer with defaults
        resource_manager
            .copy_slice_to_buffer(camera_buffer, &[CameraUniforms::default()])
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Create light uniform buffer (binding 1)
        let light_buffer = resource_manager
            .create_buffer(
                &BufferDesc::default()
                    .debug_name("light uniforms")
                    .size(LightArrayUniforms::size())
                    .usage(BufferUsage::Uniform)
                    .location(MemoryLocation::CpuToGpu),
            )
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Initialize light buffer with defaults (no lights, ambient only)
        resource_manager
            .copy_slice_to_buffer(light_buffer, &[LightArrayUniforms::default()])
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Create model uniform buffer (binding 2)
        let model_buffer = resource_manager
            .create_buffer(
                &BufferDesc::default()
                    .debug_name("model uniforms")
                    .size(ModelUniforms::size())
                    .usage(BufferUsage::Uniform)
                    .location(MemoryLocation::CpuToGpu),
            )
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Initialize model buffer with identity
        resource_manager
            .copy_slice_to_buffer(model_buffer, &[ModelUniforms::default()])
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Create bind group with all three buffers
        let scene_bind_group = resource_manager
            .create_bind_group(
                &BindGroupDesc::new(scene_bind_group_layout).bindings(&[
                    Binding::UniformBuffer(camera_buffer),
                    Binding::UniformBuffer(light_buffer),
                    Binding::UniformBuffer(model_buffer),
                ]),
            )
            .map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Initialize GPU-driven rendering infrastructure
        use crate::gpu_driven::{IndirectCommandManager, IndirectCommandManagerDesc, FrustumCullingPass, SceneDataGpu};

        let indirect_manager = IndirectCommandManager::new::<A>(
            &mut resource_manager,
            &IndirectCommandManagerDesc::default(),
        ).map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        let culling_pass = FrustumCullingPass::new::<A>(
            &mut resource_manager,
        ).map_err(|e| RenderError::InitializationFailed(e.to_string()))?;

        // Create scene data buffers (double-buffered)
        let scene_data_size = std::mem::size_of::<SceneDataGpu>();
        let scene_data_buffers = [
            resource_manager.create_buffer(
                &BufferDesc::default()
                    .debug_name("scene_data[0]")
                    .size(scene_data_size)
                    .usage(BufferUsage::Uniform | BufferUsage::Storage)
                    .location(MemoryLocation::CpuToGpu),
            ).map_err(|e| RenderError::InitializationFailed(e.to_string()))?,
            resource_manager.create_buffer(
                &BufferDesc::default()
                    .debug_name("scene_data[1]")
                    .size(scene_data_size)
                    .usage(BufferUsage::Uniform | BufferUsage::Storage)
                    .location(MemoryLocation::CpuToGpu),
            ).map_err(|e| RenderError::InitializationFailed(e.to_string()))?,
        ];

        // Create transform buffers (double-buffered, sized for max draws)
        let transform_size = std::mem::size_of::<glam::Mat4>() * indirect_manager.max_draws() as usize;
        let transform_buffers = [
            resource_manager.create_buffer(
                &BufferDesc::default()
                    .debug_name("transforms[0]")
                    .size(transform_size)
                    .usage(BufferUsage::Storage)
                    .location(MemoryLocation::CpuToGpu),
            ).map_err(|e| RenderError::InitializationFailed(e.to_string()))?,
            resource_manager.create_buffer(
                &BufferDesc::default()
                    .debug_name("transforms[1]")
                    .size(transform_size)
                    .usage(BufferUsage::Storage)
                    .location(MemoryLocation::CpuToGpu),
            ).map_err(|e| RenderError::InitializationFailed(e.to_string()))?,
        ];

        Ok(Self {
            renderer,
            resource_manager,
            swapchain,
            dispatcher,
            surface,
            material_compiler,
            scene_bind_group_layout,
            camera_buffer,
            light_buffer,
            model_buffer,
            scene_bind_group,
            indirect_manager,
            culling_pass,
            scene_data_buffers,
            transform_buffers,
            gpu_frame_index: 0,
        })
    }

    /// Access the underlying GPU API renderer.
    pub fn gpu_renderer(&self) -> &A::Renderer {
        &self.renderer
    }

    /// Get the scene bind group layout for pipeline creation.
    ///
    /// This layout is used for set 2 in material pipelines, containing:
    /// - binding 0: CameraUniforms (view-projection, camera position)
    /// - binding 1: LightArrayUniforms (lights)
    /// - binding 2: ModelUniforms (model matrix, normal matrix)
    pub fn scene_bind_group_layout(&self) -> Handle<BindGroupLayout> {
        self.scene_bind_group_layout
    }

    /// Get the scene bind group for draw commands.
    pub fn scene_bind_group(&self) -> Handle<BindGroup> {
        self.scene_bind_group
    }

    /// Update camera uniforms (view-projection matrix, camera position).
    ///
    /// Called once per render pass when the pass begins.
    pub(crate) fn update_camera(&self, camera: &CameraUniforms) -> Result<(), RenderError> {
        self.resource_manager
            .copy_slice_to_buffer(self.camera_buffer, &[*camera])
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    /// Update light uniforms.
    ///
    /// Call this once per frame to set up lighting.
    pub fn update_lights(&self, lights: &LightArrayUniforms) -> Result<(), RenderError> {
        self.resource_manager
            .copy_slice_to_buffer(self.light_buffer, &[*lights])
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    /// Update model uniforms (model matrix, normal matrix).
    ///
    /// Called per draw to set up per-object transforms.
    pub(crate) fn update_model(&self, model: &ModelUniforms) -> Result<(), RenderError> {
        self.resource_manager
            .copy_slice_to_buffer(self.model_buffer, &[*model])
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    // GPU-driven rendering methods

    /// Get the indirect command manager for GPU-driven rendering.
    pub fn indirect_manager(&self) -> &crate::gpu_driven::IndirectCommandManager {
        &self.indirect_manager
    }

    /// Get mutable access to the indirect command manager.
    pub fn indirect_manager_mut(&mut self) -> &mut crate::gpu_driven::IndirectCommandManager {
        &mut self.indirect_manager
    }

    /// Get the frustum culling pass.
    pub fn culling_pass(&self) -> &crate::gpu_driven::FrustumCullingPass {
        &self.culling_pass
    }

    /// Get mutable access to the frustum culling pass.
    pub fn culling_pass_mut(&mut self) -> &mut crate::gpu_driven::FrustumCullingPass {
        &mut self.culling_pass
    }

    /// Get the current GPU frame index.
    pub fn gpu_frame_index(&self) -> usize {
        self.gpu_frame_index
    }

    /// Get the scene data buffer for the current frame.
    pub fn scene_data_buffer(&self) -> Handle<Buffer> {
        self.scene_data_buffers[self.gpu_frame_index]
    }

    /// Get the transform buffer for the current frame.
    pub fn transform_buffer(&self) -> Handle<Buffer> {
        self.transform_buffers[self.gpu_frame_index]
    }

    /// Advance to the next GPU frame.
    ///
    /// Call this at the end of each frame to cycle double-buffered resources.
    pub fn advance_gpu_frame(&mut self) {
        self.gpu_frame_index = (self.gpu_frame_index + 1) % 2;
        self.indirect_manager.end_frame();
    }

    /// Begin a new GPU-driven frame.
    ///
    /// Resets the indirect command manager for new draw submissions.
    pub fn begin_gpu_frame(&mut self) {
        self.indirect_manager.begin_frame();
    }
}

impl<A: Api> Renderer for DefaultRenderer<A> {
    type Api = A;

    fn begin_frame(&self) -> Result<Frame<'_, A>, RenderError> {
        let span = self
            .dispatcher
            .begin_span(CommandBufferDesc::default().swapchain(Some(self.swapchain.clone())))
            .map_err(|e| RenderError::FrameBeginFailed(e.to_string()))?;

        Ok(Frame::new(span, self))
    }

    fn swapchain_format(&self) -> ImageFormat {
        self.swapchain.image_format()
    }

    fn resource_manager(&self) -> &A::ResourceManager {
        &self.resource_manager
    }

    fn resource_manager_mut(&mut self) -> &mut A::ResourceManager {
        &mut self.resource_manager
    }

    fn recreate_swapchain(&mut self, extent: Extent2D<u32>) -> Result<(), RenderError> {
        let new_swapchain = self
            .renderer
            .create_swapchain(
                SwapchainCreateDesc::new(self.resource_manager.clone(), self.surface.clone())
                    .extent(extent)
                    .old_swapchain(Some(self.swapchain.clone())),
            )
            .map_err(|e| RenderError::SwapchainCreationFailed(e.to_string()))?;

        self.swapchain = new_swapchain;
        Ok(())
    }

    fn swapchain(&self) -> &A::Swapchain {
        &self.swapchain
    }

    fn dispatcher(&self) -> &A::Dispatcher {
        &self.dispatcher
    }

    fn create_mesh<V: VertexFormat>(
        &mut self,
        desc: MeshDesc<'_, V>,
    ) -> Result<Mesh<V>, MeshError> {
        if desc.vertices.is_empty() {
            return Err(MeshError::EmptyVertices);
        }

        // Create vertex buffer
        let vb_size = desc.vertices.len() * V::stride() as usize;
        let mut vb_desc = BufferDesc::default()
            .size(vb_size)
            .usage(BufferUsage::Vertex)
            .location(MemoryLocation::CpuToGpu);

        if let Some(name) = desc.debug_name {
            vb_desc = vb_desc.debug_name(format!("{} vertices", name));
        }

        let vertex_buffer = self
            .resource_manager
            .create_buffer(&vb_desc)
            .map_err(|e| MeshError::VertexBufferCreation(e.to_string()))?;

        self.resource_manager
            .copy_slice_to_buffer(vertex_buffer, desc.vertices)
            .map_err(|e| MeshError::VertexBufferCreation(e.to_string()))?;

        // Create index buffer if present
        let index_buffer = if let Some(indices) = desc.indices {
            let ib_size = indices.byte_size();
            let mut ib_desc = BufferDesc::default()
                .size(ib_size)
                .usage(BufferUsage::Index)
                .location(MemoryLocation::CpuToGpu);
            if let Some(name) = desc.debug_name {
                ib_desc = ib_desc.debug_name(format!("{} indices", name));
            }
            let ib = self
                .resource_manager
                .create_buffer(&ib_desc)
                .map_err(|e| MeshError::IndexBufferCreation(e.to_string()))?;

            match indices {
                MeshIndices::U16(data) => self.resource_manager.copy_slice_to_buffer(ib, data),
                MeshIndices::U32(data) => self.resource_manager.copy_slice_to_buffer(ib, data),
            }
            .map_err(|e| MeshError::IndexBufferCreation(e.to_string()))?;

            Some(ib)
        } else {
            None
        };

        // Use provided bounds or default to a unit sphere at origin.
        // For accurate culling, users should provide explicit bounds via MeshDesc.
        let bounds = desc.bounds.unwrap_or_default();

        Ok(Mesh::new(
            vertex_buffer,
            index_buffer,
            desc.vertices.len() as u32,
            desc.indices,
            desc.usage,
            bounds,
            desc.debug_name,
        ))
    }

    fn create_material(&mut self, desc: &MaterialDesc) -> Result<Material, MaterialError> {
        let color_format = self.swapchain.image_format();
        let scene_layout = self.scene_bind_group_layout;
        // Default to D32Float depth format since most materials will use depth testing
        self.material_compiler.compile(
            desc,
            &mut self.resource_manager,
            color_format,
            Some(ImageFormat::D32Float),
            Some(scene_layout),
        )
    }
}
