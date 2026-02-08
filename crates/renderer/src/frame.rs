//! Per-frame command encoding.

use std::mem::ManuallyDrop;

use monarch_gpu::{
    Api, Handle, Texture,
    traits::{CommandBuffer, Dispatcher},
    types::{
        commands::BarrierDesc,
        rendering::{DrawArea, PassRendererDesc},
    },
};

use crate::{
    error::RenderError,
    render_pass::RenderPass,
    renderer::DefaultRenderer,
};

/// A single frame of rendering commands.
///
/// Created by `Renderer::begin_frame()`, this struct manages the lifecycle
/// of a command buffer. Must be explicitly submitted via `submit()`.
///
/// # Example
///
/// ```ignore
/// let mut frame = renderer.begin_frame()?;
///
/// {
///     let pass = frame.begin_swapchain_pass(
///         SwapchainPassDesc::default()
///             .with_clear_color([0.1, 0.1, 0.1, 1.0])
///     )?;
///     pass.draw_raw(&draw_desc)?;
/// }
///
/// frame.submit()?;
/// ```
pub struct Frame<'r, A: Api> {
    cmd: ManuallyDrop<A::CommandBuffer>,
    renderer: &'r DefaultRenderer<A>,
    swapchain_image: Handle<Texture>,
    submitted: bool,
}

/// Simplified description for rendering to the swapchain.
#[derive(Debug, Clone, Copy)]
pub struct SwapchainPassDesc {
    /// Clear color for the swapchain image.
    /// If None, uses black as the clear color.
    pub clear_color: Option<[f32; 4]>,
    /// Optional depth texture for depth testing.
    pub depth_texture: Option<Handle<Texture>>,
    /// Draw area configuration.
    pub draw_area: DrawArea,
}

impl Default for SwapchainPassDesc {
    fn default() -> Self {
        Self {
            clear_color: None,
            depth_texture: None,
            draw_area: DrawArea::default(),
        }
    }
}

impl SwapchainPassDesc {
    /// Create a new SwapchainPassDesc with a clear color.
    pub fn with_clear_color(color: [f32; 4]) -> Self {
        Self {
            clear_color: Some(color),
            ..Default::default()
        }
    }
}

/// Full description for a render pass with explicit control.
#[derive(Debug, Clone)]
pub struct RenderPassDesc<'a> {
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
            color_attachments: &[],
            depth_stencil_attachment: None,
            draw_area: DrawArea::default(),
        }
    }
}


impl<'r, A: Api> Frame<'r, A> {
    /// Create a new frame (internal use by Renderer).
    pub(crate) fn new(
        cmd: A::CommandBuffer,
        renderer: &'r DefaultRenderer<A>,
        swapchain_image: Handle<Texture>,
    ) -> Self {
        Self {
            cmd: ManuallyDrop::new(cmd),
            renderer,
            swapchain_image,
            submitted: false,
        }
    }

    /// Begin a render pass targeting the swapchain image.
    ///
    /// Convenience method that automatically uses the current swapchain image
    /// as the color attachment.
    pub fn begin_swapchain_pass(&self, desc: SwapchainPassDesc) -> Result<RenderPass<'_, A>, RenderError> {
        let color_attachments = [self.swapchain_image];

        let pass_desc = PassRendererDesc {
            draw_area: desc.draw_area,
            color_attachments: &color_attachments,
            depth_stencil_attachment: desc.depth_texture,
        };

        let pass_renderer = self
            .cmd
            .begin_rendering(pass_desc)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))?;

        Ok(RenderPass::new(pass_renderer, &*self.cmd))
    }

    /// Begin a render pass with explicit control over attachments.
    pub fn begin_render_pass(&self, desc: RenderPassDesc<'_>) -> Result<RenderPass<'_, A>, RenderError> {
        let pass_desc = PassRendererDesc {
            draw_area: desc.draw_area,
            color_attachments: desc.color_attachments,
            depth_stencil_attachment: desc.depth_stencil_attachment,
        };

        let pass_renderer = self
            .cmd
            .begin_rendering(pass_desc)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))?;

        Ok(RenderPass::new(pass_renderer, &*self.cmd))
    }

    /// Access the current swapchain image handle.
    pub fn swapchain_image(&self) -> Handle<Texture> {
        self.swapchain_image
    }

    /// Insert memory barriers (escape hatch for advanced synchronization).
    pub fn insert_barriers(&self, barriers: &[BarrierDesc]) -> Result<(), RenderError> {
        self.cmd
            .insert_barriers(barriers)
            .map_err(|e| RenderError::RenderPassFailed(e.to_string()))
    }

    /// Submit the frame for execution and presentation.
    ///
    /// This consumes the Frame, ensuring it cannot be used after submission.
    /// **Must be called explicitly** - dropping without submission panics in debug builds.
    pub fn submit(mut self) -> Result<(), RenderError> {
        self.submitted = true;
        // SAFETY: We're consuming self and setting submitted = true,
        // so drop won't try to use the cmd
        let cmd = unsafe { ManuallyDrop::take(&mut self.cmd) };
        self.renderer.dispatcher
            .submit_command_buffer(cmd)
            .map_err(|e| RenderError::SubmissionFailed(e.to_string()))
    }

    /// Access the underlying CommandBuffer for advanced operations.
    pub fn command_buffer(&self) -> &A::CommandBuffer {
        &self.cmd
    }

    /// Access the underlying CommandBuffer mutably for advanced operations.
    pub fn command_buffer_mut(&mut self) -> &mut A::CommandBuffer {
        &mut self.cmd
    }

    /// Access the renderer.
    pub fn renderer(&self) -> &DefaultRenderer<A> {
        self.renderer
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
