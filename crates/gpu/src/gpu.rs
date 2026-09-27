/*!
 * # Monarch GPU API Traits
 *
 * This module defines the core trait-based architecture for the Monarch GPU API.
 * It provides a high-level abstraction over GPU hardware and rendering APIs (currently Vulkan).
 *
 * ## Architecture Overview
 *
 * The API is built around several key traits that define the interface for GPU operations:
 *
 * - [`Api`]: Root trait defining associated types for the entire graphics stack
 * - [`Instance`]: Handles device enumeration, surface creation, and high-level resource management
 * - [`ResourceManager`]: Creates and manages GPU resources (buffers, textures, shaders, etc.)
 * - [`Dispatcher`]: Manages command submission and frame synchronization
 * - [`CommandBuffer`]: Represents a buffer of GPU commands
 * - [`PassRenderer`]: Handles draw calls within a render pass
 *
 * ## Usage Example
 *
 * ```rust,no_run
 * use monarch_gpu::{
 *     Api, ColorTarget, DeviceCreateDesc, DispatchCapabilities, DispatcherDesc,
 *     ImageUsage, InstanceCreateDesc, LoadOp, PassRendererDesc, PresentMode,
 *     Priority, Rgba, StoreOp, SwapchainCreateDesc, VulkanApi,
 * };
 * use monarch_gpu::traits::{CommandBuffer, Dispatcher, Instance};
 * use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
 *
 * fn clear_frame(
 *     window: &(impl HasWindowHandle + HasDisplayHandle),
 *     extent: monarch_gpu::Extent2D<u32>,
 * ) -> Result<(), Box<dyn std::error::Error>> {
 *     let instance = VulkanApi::initialize(InstanceCreateDesc {
 *         application_name: "My App",
 *         application_version: 1,
 *         raw_display_handle: Some(window.display_handle()?.as_raw()),
 *         enable_validation: cfg!(debug_assertions),
 *     })?;
 *
 *     let surface = instance.create_surface(window)?;
 *     let devices = instance.enumerate_devices(Some(&surface))?;
 *     let device = &devices[0];
 *     let dispatcher_descs = [DispatcherDesc {
 *         capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Present,
 *         priority: Priority::High,
 *     }];
 *     let device_resources = instance.create_device(DeviceCreateDesc {
 *         device_id: device.device_id,
 *         dispatcher_descs: &dispatcher_descs,
 *         queue_families: Some(&device.queue_families),
 *         ..Default::default()
 *     })?;
 *
 *     let swapchain = instance.create_swapchain(SwapchainCreateDesc {
 *         resource_manager: device_resources.resource_manager.clone(),
 *         surface,
 *         format: device.surface_details.as_ref().unwrap().supported_formats[0],
 *         usage: ImageUsage::ColorAttachment,
 *         present_mode: PresentMode::Fifo,
 *         image_count: 2,
 *         extent,
 *         old_swapchain: None,
 *     })?;
 *
 *     let dispatcher = &device_resources.dispatchers[0];
 *     let mut command_buffer = dispatcher.begin_command_buffer()?;
 *     let swapchain_image = command_buffer.bind_swapchain(&swapchain)?;
 *     let color_targets = [ColorTarget {
 *         load_op: LoadOp::Clear,
 *         store_op: StoreOp::Store,
 *         clear_color: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 },
 *         texture: swapchain_image,
 *     }];
 *
 *     let pass = command_buffer.begin_rendering(PassRendererDesc {
 *         color_attachments: &color_targets,
 *         ..Default::default()
 *     })?;
 *     drop(pass); // ends dynamic rendering via RAII
 *
 *     dispatcher.submit(vec![command_buffer])?;
 *     Ok(())
 * }
 * ```
 */

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::types;

/// Root trait defining the complete graphics API implementation.
///
/// This trait acts as the entry point and defines all associated types needed
/// for the graphics pipeline. Implementations provide concrete types for each
/// component of the rendering system.
///
/// # Associated Types
///
/// - `Instance`: Creates surfaces, enumerates devices, and creates logical devices
/// - `Surface`: Represents a drawable surface (e.g., window)
/// - `ResourceManager`: Creates GPU resources like buffers and textures
/// - `Swapchain`: Manages the presentation image chain
/// - `Dispatcher`: Begins command buffers and submits frame batches
/// - `CommandBuffer`: Records GPU commands for one frame epoch
/// - `PassRenderer`: Records draw commands within a render pass
pub trait Api {
    type Instance: Instance<A = Self>;
    type Surface: Surface<A = Self> + Clone;

    type ResourceManager: ResourceManager<A = Self> + Clone;
    type Swapchain: Swapchain<A = Self> + Clone;
    type Dispatcher: Dispatcher<A = Self> + Clone;
    type CommandBuffer: CommandBuffer<A = Self>;

    /// Initialize the graphics API and create an API instance.
    ///
    /// This is the entry point for creating a graphics context. The instance
    /// can then be used to create surfaces, enumerate devices, create logical
    /// devices, and create swapchains.
    ///
    /// # Arguments
    ///
    /// * `create_desc` - Configuration for instance initialization
    ///
    /// # Returns
    ///
    /// An API instance or a typed error if initialization fails
    fn initialize(create_desc: types::InstanceCreateDesc) -> Result<Self::Instance, types::InstanceError>;
}

/// Manages graphics devices, surfaces, and high-level resource creation.
///
/// The instance is responsible for:
/// - Creating surfaces for rendering targets (windows)
/// - Enumerating available graphics devices
/// - Creating logical devices with specified dispatchers and extensions
/// - Creating swapchains for presentation
///
/// # Typical Usage Flow
///
/// 1. Create surface with [`create_surface`](Self::create_surface)
/// 2. Enumerate devices with [`enumerate_devices`](Self::enumerate_devices)
/// 3. Create device with [`create_device`](Self::create_device)
/// 4. Create swapchain with [`create_swapchain`](Self::create_swapchain)
pub trait Instance {
    type A: Api;

    /// Create a rendering surface from a window handle.
    ///
    /// The surface represents a drawable area, typically a window, where
    /// rendered content will be displayed.
    ///
    /// # Arguments
    ///
    /// * `window_handle` - Platform-specific window handle implementing both
    ///   window and display handle traits
    ///
    /// # Returns
    ///
    /// A surface instance or an error if creation fails
    fn create_surface<W: HasWindowHandle + HasDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<<Self::A as Api>::Surface, types::InstanceError>;

    /// Enumerate available graphics devices.
    ///
    /// Returns details about all graphics devices available on the system.
    /// If a surface is provided, the results will include surface compatibility
    /// information for each device.
    ///
    /// # Arguments
    ///
    /// * `surface` - Optional surface for compatibility checking
    ///
    /// # Returns
    ///
    /// Vector of device details or an error if enumeration fails
    fn enumerate_devices(
        &self,
        surface: Option<&<Self::A as Api>::Surface>,
    ) -> Result<Vec<types::DeviceDetails>, types::InstanceError>;

    /// Create a logical graphics device with specified dispatchers.
    ///
    /// Creates a logical device from a physical device ID and configures
    /// command dispatchers with the requested capabilities (graphics, compute, etc.).
    ///
    /// # Arguments
    ///
    /// * `create_desc` - Device creation configuration including device ID, dispatchers, and extensions
    ///
    /// # Returns
    ///
    /// Device resources including resource manager and dispatchers
    fn create_device(
        &self,
        create_desc: types::DeviceCreateDesc,
    ) -> Result<DeviceResources<Self::A>, types::DeviceCreationError>;

    /// Create a swapchain for presentation.
    ///
    /// The swapchain manages a chain of images that are rendered to and
    /// presented to the screen in sequence.
    ///
    /// # Arguments
    ///
    /// * `create_desc` - Swapchain configuration including format, size, and presentation mode
    ///
    /// # Returns
    ///
    /// A swapchain instance or an error if creation fails
    fn create_swapchain(
        &self,
        create_desc: types::SwapchainCreateDesc<Self::A>,
    ) -> Result<<Self::A as Api>::Swapchain, types::SwapchainError>;

    /// Query surface capabilities for a specific device.
    ///
    /// Used by `GpuContext::recreate_swapchain` to get current surface
    /// state without full device re-enumeration.
    fn query_surface_details(
        &self,
        device_id: types::DeviceId,
        surface: &<Self::A as Api>::Surface,
    ) -> Result<types::SurfaceDetails, types::InstanceError>;
}

/// Resources returned when creating a graphics device.
///
/// Contains the resource manager for creating GPU resources and
/// the configured command dispatchers for submitting work.
pub struct DeviceResources<A: Api> {
    /// Resource manager for creating buffers, textures, shaders, etc.
    pub resource_manager: A::ResourceManager,
    /// Command dispatchers configured with the requested capabilities
    pub dispatchers: Vec<A::Dispatcher>,
    /// Runtime capabilities indicating which optional extensions are enabled.
    pub capabilities: crate::types::DeviceCapabilities,
}

/// Represents a drawable surface (typically a window).
///
/// Surfaces are platform-specific drawable areas where rendered content
/// is displayed. They are created from window handles and used with
/// swapchains for presentation.
pub trait Surface {
    type A: Api;
}

/// Manages the presentation image chain for a surface.
///
/// A swapchain contains multiple images that are rendered to in sequence
/// and presented to the screen. It handles synchronization between rendering
/// and display refresh rates.
pub trait Swapchain {
    type A: Api;

    /// Get the image format used by this swapchain.
    ///
    /// # Returns
    ///
    /// The pixel format of swapchain images
    fn image_format(&self) -> types::ImageFormat;

    /// Get the usage flags for swapchain images.
    ///
    /// # Returns
    ///
    /// Usage flags indicating how swapchain images can be used
    fn image_usage(&self) -> types::ImageUsage;

    /// Get the current extent of swapchain images.
    ///
    /// This is the resolved extent (clamped to surface capabilities), which
    /// may differ from the window size passed at creation. Size attachments
    /// that must match the swapchain (e.g. depth buffers) from this value.
    ///
    /// # Returns
    ///
    /// The extent of swapchain images in pixels
    fn extent(&self) -> types::Extent2D<u32>;
}

/// Creates and manages GPU resources.
///
/// The resource manager is responsible for creating all GPU resources
/// including buffers, textures, shaders, and samplers. It also handles data
/// uploads to GPU memory.
///
/// # Resource Types
///
/// - **Buffers**: GPU memory for vertex data, uniforms, etc.
/// - **Textures**: 2D/3D images for sampling or render targets
/// - **Samplers**: Texture sampling configurations
/// - **Shaders**: Compiled GPU programs
/// - **Semaphores**: Synchronization primitives
pub trait ResourceManager {
    type A: Api;

    /// Create a shader pipeline object.
    ///
    /// The shader description can define graphics, compute, or mesh shader stages,
    /// plus the pipeline state required for those stages.
    ///
    /// # Arguments
    ///
    /// * `shader_desc` - Shader pipeline configuration including stages and state
    ///
    /// # Returns
    ///
    /// Handle to the created shader pipeline
    fn create_shader(
        &mut self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, types::ResourceError>;

    fn destroy_shader(
        &mut self,
        shader: types::Handle<types::Shader>,
    ) -> Result<(), types::ResourceError>;

    /// Create a GPU sampler for texture sampling.
    ///
    /// Samplers define how the GPU reads texture data (filtering, wrapping, etc.).
    /// The returned handle can be used to get a bindless index via
    /// [`sampler_bindless_index`](Self::sampler_bindless_index).
    fn create_sampler(
        &mut self,
        sampler_desc: &types::SamplerDesc,
    ) -> Result<types::Handle<types::Sampler>, types::ResourceError>;

    fn destroy_sampler(
        &mut self,
        sampler: types::Handle<types::Sampler>,
    ) -> Result<(), types::ResourceError>;

    /// Get the bindless index for a sampler (for use in push constants).
    fn sampler_bindless_index(
        &self,
        sampler: types::Handle<types::Sampler>,
    ) -> Result<u32, types::ResourceError>;

    /// Create a GPU buffer for storing data.
    ///
    /// Buffers can store vertex data, uniform data, or other GPU-accessible
    /// information. The buffer description specifies size, usage, and memory location.
    ///
    /// # Arguments
    ///
    /// * `buffer_desc` - Buffer configuration including size and usage
    ///
    /// # Returns
    ///
    /// Handle to the created buffer
    fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, types::ResourceError>;

    /// Destroy a buffer.
    ///
    /// The handle is invalidated immediately (subsequent lookups fail with
    /// [`types::ResourceError::InvalidHandle`]), but the underlying GPU
    /// object and its memory are released only once no in-flight frame can
    /// still reference them. It is therefore safe to destroy a buffer right
    /// after submitting work that uses it. Because the memory is freed after
    /// this call returns, allocator failures at that point are logged rather
    /// than reported through the returned `Result`.
    fn destroy_buffer(
        &mut self,
        buffer: types::Handle<types::Buffer>,
    ) -> Result<(), types::ResourceError>;

    fn buffer_gpu_ptr(
        &self,
        buffer: types::Handle<types::Buffer>,
    ) -> Result<u64, types::ResourceError>;

    /// Create a texture for images or render targets.
    ///
    /// Textures can be used for sampling in shaders or as render targets.
    /// The description specifies dimensions, format, and usage.
    ///
    /// # Arguments
    ///
    /// * `texture_desc` - Texture configuration including size and format
    ///
    /// # Returns
    ///
    /// Handle to the created texture
    fn create_texture(
        &mut self,
        texture_desc: &types::TextureDesc,
    ) -> Result<types::Handle<types::Texture>, types::ResourceError>;

    /// Destroy a texture.
    ///
    /// Same deferred semantics as [`destroy_buffer`](Self::destroy_buffer):
    /// the handle dies now, the GPU object and memory are released once all
    /// in-flight frames that could reference them have completed, and
    /// late allocator failures are logged rather than returned.
    fn destroy_texture(
        &mut self,
        texture: types::Handle<types::Texture>,
    ) -> Result<(), types::ResourceError>;

    /// Create a semaphore for GPU synchronization.
    ///
    /// Semaphores are used to synchronize operations between different
    /// parts of the GPU pipeline or between CPU and GPU.
    ///
    /// # Arguments
    ///
    /// * `semaphore_desc` - Semaphore configuration
    ///
    /// # Returns
    ///
    /// Handle to the created semaphore
    fn create_semaphore(
        &mut self,
        semaphore_desc: &types::SemaphoreDesc,
    ) -> Result<types::Handle<types::Semaphore>, types::ResourceError>;

    fn destroy_semaphore(
        &mut self,
        semaphore: types::Handle<types::Semaphore>,
    ) -> Result<(), types::ResourceError>;

    /// Copy data from a CPU slice to a GPU buffer.
    ///
    /// This is a convenience method for uploading data to GPU buffers.
    /// The buffer must have been created with appropriate memory location.
    ///
    /// # Arguments
    ///
    /// * `copy_desc` - Copy configuration including the source slice, target buffer,
    ///   and destination offset
    ///
    /// # Returns
    ///
    /// Success or error if copy fails
    fn copy_slice_to_buffer<'a, T: Copy>(
        &self,
        copy_desc: types::SliceToBufferCopyDesc<'a, T>,
    ) -> Result<(), types::ResourceError>;

    /// Get the device capabilities indicating which optional extensions are enabled.
    ///
    /// This allows users to check which features are available on the current device
    /// and adapt their rendering behavior accordingly.
    ///
    /// # Returns
    ///
    /// Reference to the device capabilities structure
    fn capabilities(&self) -> &types::DeviceCapabilities;

    /// Get the bindless index for a texture (for use in push constants).
    ///
    /// This returns the index that can be used to access the texture in shaders
    /// via the bindless texture array. Textures are automatically registered in
    /// descriptor buffers when created with `Sampled` or `Storage` usage.
    ///
    /// # Arguments
    ///
    /// * `texture` - Handle to the texture
    ///
    /// # Returns
    ///
    /// The bindless index for the texture
    fn texture_bindless_index(
        &self,
        texture: types::Handle<types::Texture>,
    ) -> Result<u32, types::ResourceError>;
}

/// Manages command submission and frame synchronization.
///
/// Dispatchers are responsible for recording and submitting GPU commands.
/// They can have different capabilities (graphics, compute, transfer, present)
/// and manage the synchronization between frames.
pub trait Dispatcher {
    type A: Api;

    /// Generate a new command buffer for issuing GPU commands.
    ///
    /// The command buffer belongs to the dispatcher's current frame epoch.
    /// Swapchain acquisition is explicit: call [`CommandBuffer::bind_swapchain`]
    /// on at most one command buffer in a submitted batch when the frame presents.
    ///
    /// # Returns
    ///
    /// A command buffer for recording commands in the current frame epoch
    fn begin_command_buffer(&self) -> Result<<Self::A as Api>::CommandBuffer, types::SubmitError>;

    /// Submit an ordered batch of command buffers for one frame.
    ///
    /// All command buffers must come from this dispatcher and from the same
    /// frame epoch. A frame epoch may be submitted only once: begin every
    /// command buffer for a frame before calling `submit`, then submit the full
    /// batch together. At most one command buffer in the batch may bind a
    /// swapchain. Implementations return `SubmitError` when these invariants
    /// are violated.
    fn submit(
        &self,
        command_buffers: Vec<<Self::A as Api>::CommandBuffer>,
    ) -> Result<(), types::SubmitError>;

    fn submit_command_buffer(
        &self,
        command_buffer: <Self::A as Api>::CommandBuffer,
    ) -> Result<(), types::SubmitError> {
        self.submit(vec![command_buffer])
    }

    /// Poll the latest completed timed command buffer without waiting for the GPU.
    ///
    /// Returns each sample at most once. If multiple samples finish between polls,
    /// only the newest frame is retained. Untimed and abandoned recordings produce
    /// no sample. For multiple timed buffers in the same frame, which one is
    /// returned is unspecified. Timing includes GPU stalls, not just active shader execution.
    fn take_gpu_timing(&self) -> Result<Option<types::GpuTiming>, types::SubmitError>;

    /// Get the unique tag identifying this dispatcher.
    ///
    /// # Returns
    ///
    /// Dispatcher tag for identification in barriers and synchronization
    fn tag(&self) -> types::DispatcherTag;
}

/// Records GPU commands for a single frame epoch.
///
/// Command buffers record render passes, compute dispatches, copies, and
/// barriers. Presentation is associated explicitly with
/// [`bind_swapchain`](Self::bind_swapchain), and submission is performed by
/// [`Dispatcher::submit`] once the frame's command-buffer batch is complete.
pub trait CommandBuffer {
    type A: Api;
    type PassRenderer<'a>: PassRenderer<A = Self::A>
    where
        Self: 'a;

    /// Start an opt-in GPU measurement ending at command-buffer submission's final
    /// timestamp (including automatic presentation transitions, but not presentation).
    /// Call at most once per recording, outside rendering. Timestamp pools are reused.
    /// Returns `TimestampsUnsupported` when this queue cannot write timestamps.
    /// Intervals must be shorter than the queue's timestamp counter wrap period.
    ///
    /// # Panics
    /// Panics if timing has already begun on this recording.
    fn begin_gpu_timing(&mut self) -> Result<(), types::RecordError>;

    /// Begins dynamic rendering.
    ///
    /// Rendering is ended by the returned pass renderer's `Drop` implementation,
    /// so the command buffer cannot be used again until the pass goes out of scope.
    fn begin_rendering(
        &mut self,
        desc: types::PassRendererDesc,
    ) -> Result<Self::PassRenderer<'_>, types::RecordError>;

    fn bind_swapchain(
        &mut self,
        swapchain: &<Self::A as Api>::Swapchain,
    ) -> Result<types::Handle<types::Texture>, types::SwapchainError>;

    fn dispatch_compute(
        &mut self,
        desc: types::ComputeDispatchDesc,
    ) -> Result<(), types::RecordError>;

    fn dispatch_compute_indirect(
        &mut self,
        desc: types::ComputeIndirectDispatchDesc,
    ) -> Result<(), types::RecordError>;

    fn copy_buffer(
        &mut self,
        copy_desc: &types::BufferCopyDesc,
    ) -> Result<(), types::RecordError>;

    /// Copy between a buffer and texture.
    ///
    /// This records only the copy command. Callers own synchronization: transition
    /// the texture to `ImageLayout::TransferDst` before `BufferToTexture`, or to
    /// `ImageLayout::TransferSrc` before `TextureToBuffer`, and wait for GPU
    /// completion before host readback from a destination buffer.
    ///
    /// `copy_desc.regions` must contain at least one entry.
    fn copy_texture(
        &mut self,
        copy_desc: &types::TextureCopyDesc,
    ) -> Result<(), types::RecordError>;

    fn insert_barriers(
        &mut self,
        barrier_descs: &[types::BarrierDesc],
    ) -> Result<(), types::RecordError>;
}

/// Records draw commands within a render pass.
///
/// Pass renderers are used to record drawing operations that render
/// geometry to the current render targets. They handle shader binding,
/// vertex data, and draw call submission.
pub trait PassRenderer {
    type A: Api;

    /// Record a draw command.
    ///
    /// This records a draw call that renders geometry using the specified
    /// shader, vertex data, and other rendering state.
    ///
    /// # Arguments
    ///
    /// * `draw_desc` - Description of what and how to draw
    ///
    /// # Returns
    ///
    /// Success or error if draw recording fails
    fn draw(
        &mut self,
        draw_desc: &types::DrawDesc,
    ) -> Result<(), types::RecordError>;

    /// Record an indirect indexed draw command with GPU-driven count.
    ///
    /// This records a draw call that reads draw parameters and count from GPU buffers,
    /// enabling GPU-driven rendering workflows where culling is performed on the GPU.
    /// Uses `vkCmdDrawIndexedIndirectCount` internally.
    ///
    /// # Arguments
    ///
    /// * `draw_desc` - Description of indirect draw parameters including buffers
    ///
    /// # Returns
    ///
    /// Success or error if draw recording fails
    fn draw_indirect(
        &mut self,
        draw_desc: &types::IndirectDrawDesc,
    ) -> Result<(), types::RecordError>;

    /// Record a draw command for a mesh pipeline.
    ///
    /// This records a draw call that renders geometry using the specified
    /// shader, vertex data, and other rendering state.
    ///
    /// # Arguments
    ///
    /// * `draw_desc` - Description of what and how to draw
    ///
    /// # Returns
    ///
    /// Success or error if draw recording fails
    fn draw_mesh(
        &mut self,
        draw_desc: &types::MeshDrawDesc,
    ) -> Result<(), types::RecordError>;

    fn draw_mesh_indirect(
        &mut self,
        draw_desc: &types::MeshIndirectDrawDesc,
    ) -> Result<(), types::RecordError>;
}
