//! Per-frame command encoding.

use std::mem::ManuallyDrop;

use monarch_gpu::{
    Api, Handle, Texture,
    temp_allocator::TempBuffer,
    traits::CommandBuffer,
    types::{
        commands::BarrierDesc,
        rendering::{DrawArea, PassRendererDesc},
    },
};

use crate::{
    camera::Camera,
    error::RenderError,
    light::{CameraUniforms, LightArrayUniforms, LightingDesc},
    render_pass::RenderPass,
    renderer::DefaultRenderer,
};

/// A single frame of rendering commands.
///
/// Created by `Renderer::begin_frame()`, this struct manages the lifecycle
/// of a rendering span. Must be explicitly submitted via `submit()`.
///
/// # Example
///
/// ```ignore
/// let frame = renderer.begin_frame()?;
/// frame.set_lighting(&lighting)?;
///
/// {
///     let pass = frame.begin_swapchain_pass(
///         SwapchainPassDesc::new(&camera)
///             .clear_color([0.1, 0.1, 0.1, 1.0])
///     )?;
///     pass.draw(&DrawCommand::new(&mesh, &material, transform))?;
/// }
///
/// frame.submit()?;
/// ```
pub struct Frame<'r, A: Api> {
    span: ManuallyDrop<A::CommandBuffer>,
    renderer: &'r DefaultRenderer<A>,
    submitted: bool,
}

/// Simplified description for rendering to the swapchain.
#[derive(Debug, Clone, Copy, monarch_builder_macro::ChainableBuilder)]
pub struct SwapchainPassDesc<'a> {
    /// Camera for this render pass (required).
    pub camera: Option<&'a Camera>,
    /// Clear color for the swapchain image (currently always clears).
    /// If None, uses black as the clear color.
    pub clear_color: Option<[f32; 4]>,
    /// Optional depth texture for depth testing.
    pub depth_texture: Option<Handle<Texture>>,
    /// Draw area configuration.
    pub draw_area: DrawArea,
}

impl Default for SwapchainPassDesc<'_> {
    fn default() -> Self {
        Self {
            camera: None,
            clear_color: None,
            depth_texture: None,
            draw_area: DrawArea::default(),
        }
    }
}

impl<'a> SwapchainPassDesc<'a> {
    /// Create a new SwapchainPassDesc with the required camera.
    pub fn new(camera: &'a Camera) -> Self {
        Self {
            camera: Some(camera),
            ..Default::default()
        }
    }

    /// Create a new SwapchainPassDesc with camera and clear color.
    pub fn with_clear(camera: &'a Camera, color: [f32; 4]) -> Self {
        Self {
            camera: Some(camera),
            clear_color: Some(color),
            ..Default::default()
        }
    }
}

/// Full description for a render pass with explicit control.
#[derive(Debug, Clone, monarch_builder_macro::ChainableBuilder)]
pub struct RenderPassDesc<'a> {
    /// Camera for this render pass (required).
    pub camera: Option<&'a Camera>,
    /// Color attachment textures.
    pub color_attachments: &'a [Handle<Texture>],
    /// Optional depth/stencil attachment.
    pub depth_stencil_attachment: Option<Handle<Texture>>,
    /// Draw area configuration.
    pub draw_area: DrawArea,
}

impl Default for RenderPassDesc<'_> {
    fn default() -> Self {
        Self {
            camera: None,
            color_attachments: &[],
            depth_stencil_attachment: None,
            draw_area: DrawArea::default(),
        }
    }
}

impl<'a> RenderPassDesc<'a> {
    /// Create a new RenderPassDesc with the required camera.
    pub fn new(camera: &'a Camera) -> Self {
        Self {
            camera: Some(camera),
            ..Default::default()
        }
    }
}


impl<'r, A: Api> Frame<'r, A> {
    /// Create a new frame (internal use by Renderer).
    pub(crate) fn new(span: A::CommandBuffer, renderer: &'r DefaultRenderer<A>) -> Self {
        Self {
            span: ManuallyDrop::new(span),
            renderer,
            submitted: false,
        }
    }

    /// Begin a render pass targeting the swapchain image.
    ///
    /// Convenience method that automatically uses the current swapchain image
    /// as the color attachment. Requires a camera in the descriptor.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let pass = frame.begin_swapchain_pass(
    ///     SwapchainPassDesc::new(&camera)
    ///         .clear_color([0.1, 0.1, 0.1, 1.0])
    /// )?;
    /// ```
    pub fn begin_swapchain_pass(&self, desc: SwapchainPassDesc<'_>) -> Result<RenderPass<'_, A>, RenderError> {
        let camera = desc.camera.ok_or_else(|| {
            RenderError::RenderPassFailed("Camera is required for render pass".into())
        })?;

        // Update camera uniforms once for this pass
        let camera_uniforms = CameraUniforms::from_camera(camera);
        self.renderer.update_camera(&camera_uniforms)?;

        let swapchain_image = self.span.swapchain_image();
        let color_attachments = [swapchain_image];

        let pass_desc = PassRendererDesc::default()
            .draw_area(desc.draw_area)
            .color_attachments(&color_attachments)
            .depth_stencil_attachment(desc.depth_texture);

        let pass_renderer = self
            .span
            .begin_rendering(pass_desc)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))?;

        let scene_bind_group = self.renderer.scene_bind_group();
        Ok(RenderPass::new(pass_renderer, &*self.span, self.renderer, scene_bind_group))
    }

    /// Begin a render pass with explicit control over attachments.
    ///
    /// Requires a camera in the descriptor.
    pub fn begin_render_pass(&self, desc: RenderPassDesc<'_>) -> Result<RenderPass<'_, A>, RenderError> {
        let camera = desc.camera.ok_or_else(|| {
            RenderError::RenderPassFailed("Camera is required for render pass".into())
        })?;

        // Update camera uniforms once for this pass
        let camera_uniforms = CameraUniforms::from_camera(camera);
        self.renderer.update_camera(&camera_uniforms)?;

        let pass_desc = PassRendererDesc::default()
            .draw_area(desc.draw_area)
            .color_attachments(desc.color_attachments)
            .depth_stencil_attachment(desc.depth_stencil_attachment);

        let pass_renderer = self
            .span
            .begin_rendering(pass_desc)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))?;

        let scene_bind_group = self.renderer.scene_bind_group();
        Ok(RenderPass::new(pass_renderer, &*self.span, self.renderer, scene_bind_group))
    }

    /// Access the current swapchain image handle.
    pub fn swapchain_image(&self) -> Handle<Texture> {
        self.span.swapchain_image()
    }

    /// Insert memory barriers (escape hatch for advanced synchronization).
    pub fn insert_barriers(&self, barriers: &[BarrierDesc]) -> Result<(), RenderError> {
        self.span
            .insert_barriers(barriers)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))
    }

    /// Allocate a temporary buffer for this frame.
    /// Data is valid only until frame submission.
    pub fn allocate_temp_buffer(&mut self, size: u32) -> Result<TempBuffer, RenderError> {
        self.span
            .allocate_temp_buffer(size)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))
    }

    /// Submit the frame for execution and presentation.
    ///
    /// This consumes the Frame, ensuring it cannot be used after submission.
    /// **Must be called explicitly** - dropping without submission panics in debug builds.
    pub fn submit(mut self) -> Result<(), RenderError> {
        self.submitted = true;
        // SAFETY: We're consuming self and setting submitted = true,
        // so drop won't try to use the span
        let span = unsafe { ManuallyDrop::take(&mut self.span) };
        span.submit()
            .map_err(|e| RenderError::SubmissionFailed(e.to_string()))
    }

    /// Access the underlying Span for advanced operations.
    pub fn span(&self) -> &A::CommandBuffer {
        &self.span
    }

    /// Access the underlying Span mutably for advanced operations.
    pub fn span_mut(&mut self) -> &mut A::CommandBuffer {
        &mut self.span
    }

    /// Access the renderer.
    pub fn renderer(&self) -> &DefaultRenderer<A> {
        self.renderer
    }

    /// Set lighting for this frame.
    ///
    /// Converts the lighting descriptor to GPU uniforms and updates the light buffer.
    /// Call this once per frame before rendering to set up lighting.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let sun = DirectionalLightDesc::default()
    ///     .direction([-0.5, -1.0, -0.3])
    ///     .intensity(80_000.0);
    ///
    /// let lights = [sun.into()];
    /// frame.set_lighting(&LightingDesc::new(&lights))?;
    /// ```
    pub fn set_lighting(&self, desc: &LightingDesc<'_>) -> Result<(), RenderError> {
        let uniforms = LightArrayUniforms::from_desc(desc);
        self.renderer.update_lights(&uniforms)
    }
}

impl<A: Api> Drop for Frame<'_, A> {
    fn drop(&mut self) {
        if !self.submitted {
            #[cfg(debug_assertions)]
            panic!("Frame dropped without calling submit()! Call frame.submit() to present the frame.");
        }
    }
}
