/*!
 * # Monarch GPU API Traits
 *
 * This module defines the core trait-based architecture for the Monarch renderer.
 * It provides a high-level abstraction over GPU hardware and rendering APIs (currently Vulkan).
 *
 * ## Architecture Overview
 *
 * The API is built around several key traits that define the interface for GPU operations:
 *
 * - [`Api`]: Root trait defining associated types for the entire graphics stack
 * - [`Renderer`]: Handles device enumeration, surface creation, and high-level resource management
 * - [`ResourceManager`]: Creates and manages GPU resources (buffers, textures, shaders, etc.)
 * - [`Dispatcher`]: Manages command submission and frame synchronization
 * - [`Span`]: Represents a single span of rendering commands
 * - [`PassRenderer`]: Handles draw calls within a render pass
 *
 * ## Usage Example
 *
 * ```rust,ignore
 * use monarch_gpu::{Api, VulkanApi, RendererCreateDesc};
 *
 * // Initialize the graphics API
 * let renderer = VulkanApi::initialize(RendererCreateDesc {
 *     application_name: "My App",
 *     application_version: 1,
 *     raw_display_handle: Some(display_handle),
 *     enable_validation: true,
 * })?;
 *
 * // Create surface and device
 * let surface = renderer.create_surface(&window)?;
 * let device_resources = renderer.create_device(device_id, dispatcher_descs)?;
 *
 * // Begin frame and render
 * let span = dispatcher.begin_span(desc)?;
 * let pass_renderer = frame.begin_rendering(pass_desc)?;
 * pass_renderer.draw(&draw_desc)?;
 * frame.end_rendering(pass_renderer)?;
 * frame.submit()?;
 * ```
 */

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::error::Error;

use crate::types;

/// Root trait defining the complete graphics API implementation.
///
/// This trait acts as the entry point and defines all associated types needed
/// for the graphics pipeline. Implementations provide concrete types for each
/// component of the rendering system.
///
/// # Associated Types
///
/// - `Renderer`: Creates and manages graphics devices and surfaces
/// - `Surface`: Represents a drawable surface (e.g., window)
/// - `ResourceManager`: Creates GPU resources like buffers and textures
/// - `Swapchain`: Manages the presentation buffer chain
/// - `Dispatcher`: Submits commands and manages frame synchronization
/// - `Span`: Single span of rendering commands
/// - `PassRenderer`: Records draw commands within a render pass
pub trait Api {
    type Renderer: Renderer<A = Self>;
    type Surface: Surface<A = Self> + Clone;

    type ResourceManager: ResourceManager<A = Self> + Clone;
    type Swapchain: Swapchain<A = Self> + Clone;
    type Dispatcher: Dispatcher<A = Self> + Clone;
    type Span: Span<A = Self>;
    type PassRenderer: PassRenderer<A = Self>;

    /// Initialize the graphics API and create a renderer instance.
    ///
    /// This is the entry point for creating a graphics context. The renderer
    /// can then be used to enumerate devices, create surfaces, and manage
    /// high-level rendering resources.
    ///
    /// # Arguments
    ///
    /// * `create_desc` - Configuration for renderer initialization
    ///
    /// # Returns
    ///
    /// A renderer instance or an error if initialization fails
    fn initialize(create_desc: types::RendererCreateDesc) -> Result<Self::Renderer, Box<dyn Error>>;
}

/// Manages graphics devices, surfaces, and high-level resource creation.
///
/// The renderer is responsible for:
/// - Enumerating available graphics devices
/// - Creating surfaces for rendering targets (windows)
/// - Creating logical devices with specified capabilities
/// - Managing swapchains for presentation
///
/// # Typical Usage Flow
///
/// 1. Create surface with [`create_surface`](Self::create_surface)
/// 2. Enumerate devices with [`enumerate_devices`](Self::enumerate_devices)
/// 3. Create device with [`create_device`](Self::create_device)
/// 4. Create swapchain with [`create_swapchain`](Self::create_swapchain)
pub trait Renderer {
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
    ) -> Result<<Self::A as Api>::Surface, Box<dyn Error>>;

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
    ) -> Result<Vec<types::DeviceDetails>, Box<dyn Error>>;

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
    ) -> Result<DeviceResources<Self::A>, Box<dyn Error>>;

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
    ) -> Result<<Self::A as Api>::Swapchain, Box<dyn Error>>;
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
}

/// Creates and manages GPU resources.
///
/// The resource manager is responsible for creating all GPU resources
/// including buffers, textures, shaders, and descriptor sets. It also
/// handles data uploads to GPU memory.
///
/// # Resource Types
///
/// - **Buffers**: GPU memory for vertex data, uniforms, etc.
/// - **Textures**: 2D/3D images for sampling or render targets
/// - **Shaders**: Compiled GPU programs
/// - **Bind Groups**: Descriptor sets for binding resources to shaders
/// - **Semaphores**: Synchronization primitives
pub trait ResourceManager {
    type A: Api;

    /// Create a bind group layout defining resource binding structure.
    ///
    /// Bind group layouts describe how resources (textures, buffers, samplers)
    /// are organized and bound to shaders.
    ///
    /// # Arguments
    ///
    /// * `layout_desc` - Description of binding layout structure
    ///
    /// # Returns
    ///
    /// Handle to the created bind group layout
    fn create_bind_group_layout(
        &self,
        layout_desc: &types::BindGroupLayoutDesc,
    ) -> Result<types::Handle<types::BindGroupLayout>, Box<dyn Error>>;

    /// Create a bind group with actual resource bindings.
    ///
    /// Bind groups contain the actual resources (textures, buffers) that
    /// are bound to shaders according to a bind group layout.
    ///
    /// # Arguments
    ///
    /// * `group_desc` - Description of resource bindings
    ///
    /// # Returns
    ///
    /// Handle to the created bind group
    fn create_bind_group(
        &self,
        group_desc: &types::BindGroupDesc,
    ) -> Result<types::Handle<types::BindGroup>, Box<dyn Error>>;

    /// Create a pipeline object from vertex and fragment stages.
    ///
    /// Shaders are compiled GPU programs that process vertices and fragments.
    /// The shader description includes SPIR-V bytecode and graphics state.
    ///
    /// # Arguments
    ///
    /// * `pipeline_desc` - Pipeline configuration including bytecode and state
    ///
    /// # Returns
    ///
    /// Handle to the created pipeline
    fn create_pipeline(
        &mut self,
        pipeline_desc: &types::PipelineDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>>;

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
    ) -> Result<types::Handle<types::Buffer>, Box<dyn Error>>;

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
    ) -> Result<types::Handle<types::Texture>, Box<dyn Error>>;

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
    ) -> Result<types::Handle<types::Semaphore>, Box<dyn Error>>;

    /// Copy data from a CPU slice to a GPU buffer.
    ///
    /// This is a convenience method for uploading data to GPU buffers.
    /// The buffer must have been created with appropriate memory location.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Target buffer handle
    /// * `slice` - Source data slice to copy
    ///
    /// # Returns
    ///
    /// Success or error if copy fails
    fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice: &[T],
    ) -> Result<(), Box<dyn Error>>;

    /// Get the device capabilities indicating which optional extensions are enabled.
    ///
    /// This allows users to check which features are available on the current device
    /// and adapt their rendering behavior accordingly.
    ///
    /// # Returns
    ///
    /// Reference to the device capabilities structure
    fn capabilities(&self) -> &types::DeviceCapabilities;
}

/// Manages command submission and frame synchronization.
///
/// Dispatchers are responsible for recording and submitting GPU commands.
/// They can have different capabilities (graphics, compute, transfer, present)
/// and manage the synchronization between frames.
pub trait Dispatcher {
    type A: Api;

    /// Begin a new frame of rendering commands.
    ///
    /// This starts a new frame and optionally acquires the next swapchain image
    /// for presentation. The returned frame object is used to record commands.
    ///
    /// # Arguments
    ///
    /// * `desc` - Span description, optionally including swapchain
    ///
    /// # Returns
    ///
    /// A frame object for recording commands
    fn begin_span(
        &self,
        desc: types::BeginSpanDesc<<Self::A as Api>::Swapchain>,
    ) -> Result<<Self::A as Api>::Span, Box<dyn Error>>;

    /// Get the unique tag identifying this dispatcher.
    ///
    /// # Returns
    ///
    /// Dispatcher tag for identification in barriers and synchronization
    fn tag(&self) -> types::DispatcherTag;
}

/// Represents a single span of GPU commands.
///
/// Spans encapsulate all GPU work for a single span of rendering.
/// They handle render pass management, resource barriers, and final
/// command submission.
pub trait Span {
    type A: Api;

    /// Begin a render pass for recording draw commands.
    ///
    /// This starts a render pass with the specified color and depth attachments.
    /// The returned pass renderer is used to record draw calls.
    ///
    /// # Arguments
    ///
    /// * `desc` - Render pass description including attachments and draw area
    ///
    /// # Returns
    ///
    /// A pass renderer for recording draw commands
    fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<<Self::A as Api>::PassRenderer, Box<dyn Error>>;

    /// End the current render pass.
    ///
    /// This finalizes the render pass and prepares for command submission.
    ///
    /// # Arguments
    ///
    /// * `pass_renderer` - The pass renderer to end
    ///
    /// # Returns
    ///
    /// Success or error if ending fails
    fn end_rendering(
        &self,
        pass_renderer: <Self::A as Api>::PassRenderer,
    ) -> Result<(), Box<dyn Error>>;

    /// Dispatch a compute shader outside of a render pass.
    ///
    /// This dispatches a compute shader for general purpose GPU computing.
    /// Compute shaders run outside of the graphics pipeline and render passes.
    ///
    /// # Arguments
    ///
    /// * `desc` - Compute dispatch description including shader and workgroup counts
    ///
    /// # Returns
    ///
    /// Success or error if dispatch fails
    fn dispatch_compute(
        &self,
        desc: types::ComputeDispatchDesc,
    ) -> Result<(), Box<dyn Error>>;

    /// Submit all recorded commands for execution.
    ///
    /// This finalizes the frame and submits all recorded commands to the GPU.
    /// If a swapchain was provided, this will also present the rendered image.
    ///
    /// # Returns
    ///
    /// Success or error if submission fails
    fn submit(self) -> Result<(), Box<dyn Error>>;

    /// Get the current swapchain image for rendering.
    ///
    /// # Returns
    ///
    /// Handle to the current swapchain image texture
    fn swapchain_image(&self) -> types::Handle<types::Texture>;

    /// Insert memory and synchronization barriers.
    ///
    /// Barriers ensure proper ordering and synchronization of GPU operations.
    /// They are necessary when transitioning resources between different usages.
    ///
    /// # Arguments
    ///
    /// * `barrier_descs` - Array of barrier descriptors
    ///
    /// # Returns
    ///
    /// Success or error if barrier insertion fails
    fn insert_barriers(
        &self,
        barrier_descs: &[types::BarrierDesc],
    ) -> Result<(), Box<dyn Error>>;

    /// Upload data to a texture.
    ///
    /// This copies data from a buffer to a texture, typically used for
    /// loading image data or updating texture contents.
    ///
    /// # Arguments
    ///
    /// * `upload_desc` - Description of the upload operation
    ///
    /// # Returns
    ///
    /// Success or error if upload fails
    fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>>;

    /// Allocate a temporary buffer for per-frame data.
    ///
    /// This provides zero-cost bump allocation for temporary data that is
    /// only needed during the current frame. The buffer is automatically
    /// recycled when the frame is submitted.
    ///
    /// Uses the same minimum alignment as the main allocator for consistency.
    ///
    /// # Arguments
    ///
    /// * `size` - Size of the allocation in bytes
    ///
    /// # Returns
    ///
    /// A temporary buffer handle with mapped memory access
    fn allocate_temp_buffer(
        &mut self,
        size: u32,
    ) -> Result<crate::temp_allocator::TempBuffer, Box<dyn Error>>;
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
        &self,
        draw_desc: &types::GraphicsDrawDesc,
    ) -> Result<(), Box<dyn Error>>;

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
        &self,
        draw_desc: &types::MeshDrawDesc,
    ) -> Result<(), Box<dyn Error>>;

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
        &self,
        draw_desc: &types::IndirectDrawDesc,
    ) -> Result<(), Box<dyn Error>>;
}
