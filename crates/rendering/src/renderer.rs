//! Top-level renderer context wrapping GPU components.

use monarch_gpu::{
    Api,
    traits::{CommandBuffer, Dispatcher, Instance, ResourceManager, Swapchain},
    types::{
        primitives::Extent2D,
        rendering::{BufferUsage, ImageFormat},
    },
};

use crate::{
    error::RenderError,
    frame::Frame,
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
    fn begin_frame(&mut self) -> Result<Frame<'_, Self::Api>, RenderError>;

    /// Get the swapchain image format for pipeline creation.
    fn swapchain_format(&self) -> ImageFormat;

    /// Access the underlying resource manager for custom resource creation.
    fn resource_manager(&self) -> &<Self::Api as Api>::ResourceManager;

    /// Access the underlying resource manager mutably.
    fn resource_manager_mut(&mut self) -> &mut <Self::Api as Api>::ResourceManager;

    /// Recreate swapchain (e.g., on window resize).
    ///
    /// The renderer no longer owns the instance or surface, so they must be
    /// provided by the caller.
    fn recreate_swapchain(
        &mut self,
        instance: &<Self::Api as Api>::Instance,
        surface: &<Self::Api as Api>::Surface,
        extent: Extent2D<u32>,
    ) -> Result<(), RenderError>;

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
}

/// Default high-level renderer wrapping pre-created GPU components.
///
/// Takes ownership of a ResourceManager, Swapchain, and Dispatcher that
/// the caller has already created. This decouples rendering from device
/// initialization, enabling the caller to manage GPU lifecycle independently.
///
/// # Example
///
/// ```ignore
/// use monarch_rendering::{DefaultRenderer, RendererDesc, Renderer};
/// use monarch_gpu::VulkanApi;
///
/// // Caller creates GPU resources first
/// let renderer = DefaultRenderer::<VulkanApi>::new(RendererDesc {
///     resource_manager,
///     swapchain,
///     dispatcher,
/// });
///
/// loop {
///     let frame = renderer.begin_frame()?;
///     // ... record draw commands ...
///     frame.submit()?;
/// }
/// ```
pub struct DefaultRenderer<A: Api> {
    resource_manager: A::ResourceManager,
    swapchain: A::Swapchain,
    pub(crate) dispatcher: A::Dispatcher,
}

/// Configuration for creating a [`DefaultRenderer`].
///
/// All GPU resources must be pre-created by the caller.
pub struct RendererDesc<A: Api> {
    /// Resource manager for buffer/texture creation.
    pub resource_manager: A::ResourceManager,
    /// Swapchain for presentation.
    pub swapchain: A::Swapchain,
    /// Dispatcher for command buffer submission.
    pub dispatcher: A::Dispatcher,
}

impl<A: Api> DefaultRenderer<A> {
    /// Create a new renderer from pre-created GPU resources.
    pub fn new(desc: RendererDesc<A>) -> Self {
        Self {
            resource_manager: desc.resource_manager,
            swapchain: desc.swapchain,
            dispatcher: desc.dispatcher,
        }
    }
}

impl<A: Api> Renderer for DefaultRenderer<A> {
    type Api = A;

    fn begin_frame(&mut self) -> Result<Frame<'_, A>, RenderError> {
        let mut cmd = self.dispatcher
            .begin_command_buffer()
            .map_err(|e| RenderError::FrameBeginFailed(e.to_string()))?;

        let swapchain_image = cmd
            .bind_swapchain(&self.swapchain)
            .map_err(|e| RenderError::FrameBeginFailed(e.to_string()))?;

        Ok(Frame::new(cmd, self, swapchain_image))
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

    fn recreate_swapchain(
        &mut self,
        instance: &A::Instance,
        surface: &A::Surface,
        extent: Extent2D<u32>,
    ) -> Result<(), RenderError> {
        let mut swapchain_desc = monarch_gpu::types::presentation::SwapchainCreateDesc::new(
            self.resource_manager.clone(),
            surface.clone(),
        );
        swapchain_desc.extent = extent;
        swapchain_desc.old_swapchain = Some(self.swapchain.clone());

        let new_swapchain = instance
            .create_swapchain(swapchain_desc)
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

        let vertex_buffer = self.resource_manager
            .create_buffer(&monarch_gpu::BufferDesc {
                debug_name: desc.debug_name.map(|name| format!("{} vertices", name)),
                size: desc.vertices.len() * V::stride() as usize,
                usage: BufferUsage::Storage,
                location: monarch_gpu::MemoryLocation::CpuToGpu,
                scheme: monarch_gpu::BufferScheme::Managed,
            })
            .map_err(|e| MeshError::VertexBufferCreation(e.to_string()))?;

        self.resource_manager
            .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                slice: desc.vertices,
                buffer: vertex_buffer,
                offset: 0,
            })
            .map_err(|e| MeshError::VertexBufferCreation(e.to_string()))?;

        // Create index buffer if present
        let index_buffer = if let Some(indices) = desc.indices {
            let ib = self.resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: desc.debug_name.map(|name| format!("{} indices", name)),
                    size: indices.byte_size(),
                    usage: monarch_gpu::BufferUsage::Index,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    scheme: monarch_gpu::BufferScheme::Managed,
                })
                .map_err(|e| MeshError::IndexBufferCreation(e.to_string()))?;

            match indices {
                MeshIndices::U16(data) => self.resource_manager.copy_slice_to_buffer(
                    monarch_gpu::SliceToBufferCopyDesc { slice: data, buffer: ib, offset: 0 },
                ),
                MeshIndices::U32(data) => self.resource_manager.copy_slice_to_buffer(
                    monarch_gpu::SliceToBufferCopyDesc { slice: data, buffer: ib, offset: 0 },
                ),
            }
            .map_err(|e| MeshError::IndexBufferCreation(e.to_string()))?;

            Some(ib)
        } else {
            None
        };

        // Use provided bounds or default to a unit sphere at origin.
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
}
