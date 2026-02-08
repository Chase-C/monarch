//! Render pass for recording draw commands.

use monarch_gpu::{
    Api,
    traits::{CommandBuffer, PassRenderer as GpuPassRenderer},
    types::commands::{DrawDesc, MeshDrawDesc},
};

use crate::error::RenderError;

/// Active render pass for recording draw commands.
///
/// Created by `Frame::begin_render_pass()` or `Frame::begin_swapchain_pass()`.
/// The pass is automatically ended when this struct is dropped.
///
/// # Example
///
/// ```ignore
/// let pass = frame.begin_swapchain_pass(SwapchainPassDesc::default())?;
///
/// pass.draw_raw(&draw_desc)?;
/// pass.end()?; // Or let it drop
/// ```
pub struct RenderPass<'f, A: Api> {
    pass_renderer: Option<<A::CommandBuffer as CommandBuffer>::PassRenderer<'f>>,
    cmd: &'f A::CommandBuffer,
}

impl<'f, A: Api> RenderPass<'f, A> {
    /// Create a new render pass (internal use by Frame).
    pub(crate) fn new(
        pass_renderer: <A::CommandBuffer as CommandBuffer>::PassRenderer<'f>,
        cmd: &'f A::CommandBuffer,
    ) -> Self {
        Self {
            pass_renderer: Some(pass_renderer),
            cmd,
        }
    }

    /// Draw with a DrawDesc (primary draw method).
    ///
    /// In the bindless architecture, all resource binding is done via push
    /// constants in the DrawDesc. The caller is responsible for setting up
    /// the shader, push data, and index buffer.
    pub fn draw(&self, desc: &DrawDesc) -> Result<(), RenderError> {
        let pass_renderer = self
            .pass_renderer
            .as_ref()
            .ok_or_else(|| RenderError::DrawFailed("Render pass already ended".into()))?;

        pass_renderer
            .draw(desc)
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    /// Draw with mesh shaders.
    pub fn draw_mesh_shader(&self, desc: &MeshDrawDesc) -> Result<(), RenderError> {
        let pass_renderer = self
            .pass_renderer
            .as_ref()
            .ok_or_else(|| RenderError::DrawFailed("Render pass already ended".into()))?;

        pass_renderer
            .draw_mesh(desc)
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    /// Explicitly end the render pass.
    ///
    /// Called automatically on drop, but can be called early if needed.
    pub fn end(mut self) -> Result<(), RenderError> {
        if let Some(pass_renderer) = self.pass_renderer.take() {
            self.cmd
                .end_rendering(pass_renderer)
                .map_err(|e| RenderError::RenderPassFailed(e.to_string()))?;
        }
        Ok(())
    }

    /// Access the underlying PassRenderer for advanced operations.
    pub fn pass_renderer(&self) -> Option<&<A::CommandBuffer as CommandBuffer>::PassRenderer<'f>> {
        self.pass_renderer.as_ref()
    }
}

impl<A: Api> Drop for RenderPass<'_, A> {
    fn drop(&mut self) {
        if let Some(pass_renderer) = self.pass_renderer.take() {
            // End the pass - errors here are logged but cannot propagate
            let _ = self.cmd.end_rendering(pass_renderer);
        }
    }
}
