//! Render pass for recording draw commands.

use glam::Mat4;
use monarch_gpu::{
    Api, BindGroup, Handle,
    traits::{PassRenderer as GpuPassRenderer, CommandBuffer},
    types::commands::{GraphicsDrawDesc, MeshDrawDesc},
};

use crate::error::RenderError;
use crate::light::ModelUniforms;
use crate::material::Material;
use crate::mesh::{Mesh, VertexFormat};
use crate::renderer::DefaultRenderer;

/// Command to draw a mesh with a material and transform.
///
/// # Example
///
/// ```ignore
/// pass.draw(&DrawCommand::new(&mesh, &material, transform))?;
/// ```
#[derive(Clone, Copy)]
pub struct DrawCommand<'a, V: VertexFormat> {
    /// The mesh to draw.
    pub mesh: &'a Mesh<V>,
    /// The material to use.
    pub material: &'a Material,
    /// Model transform matrix.
    pub transform: Mat4,
}

impl<'a, V: VertexFormat> DrawCommand<'a, V> {
    /// Create a new draw command.
    pub fn new(mesh: &'a Mesh<V>, material: &'a Material, transform: Mat4) -> Self {
        Self {
            mesh,
            material,
            transform,
        }
    }

    /// Create a draw command with identity transform.
    pub fn identity(mesh: &'a Mesh<V>, material: &'a Material) -> Self {
        Self::new(mesh, material, Mat4::IDENTITY)
    }
}

/// Active render pass for recording draw commands.
///
/// Created by `Frame::begin_render_pass()` or `Frame::begin_swapchain_pass()`.
/// The pass is automatically ended when this struct is dropped.
///
/// # Example
///
/// ```ignore
/// let pass = frame.begin_swapchain_pass(
///     SwapchainPassDesc::new(&camera).clear_color([0.1, 0.1, 0.1, 1.0])
/// )?;
///
/// pass.draw(&DrawCommand::new(&mesh, &material, transform))?;
/// pass.end()?; // Or let it drop
/// ```
pub struct RenderPass<'f, A: Api> {
    pass_renderer: Option<A::PassRenderer>,
    span: &'f A::CommandBuffer,
    renderer: &'f DefaultRenderer<A>,
    /// Scene bind group (set 2) for camera, transforms, and lights.
    scene_bind_group: Handle<BindGroup>,
}

impl<'f, A: Api> RenderPass<'f, A> {
    /// Create a new render pass (internal use by Frame).
    pub(crate) fn new(
        pass_renderer: A::PassRenderer,
        span: &'f A::CommandBuffer,
        renderer: &'f DefaultRenderer<A>,
        scene_bind_group: Handle<BindGroup>,
    ) -> Self {
        Self {
            pass_renderer: Some(pass_renderer),
            span,
            renderer,
            scene_bind_group,
        }
    }

    /// Draw a mesh with a material and transform.
    ///
    /// Updates the model uniforms and issues the draw call.
    ///
    /// # Example
    ///
    /// ```ignore
    /// for object in objects {
    ///     pass.draw(&DrawCommand::new(&object.mesh, &object.material, object.transform))?;
    /// }
    /// ```
    pub fn draw<V: VertexFormat>(&self, cmd: &DrawCommand<'_, V>) -> Result<(), RenderError> {
        // Update model uniforms
        let model_uniforms = ModelUniforms::from_transform(cmd.transform);
        self.renderer.update_model(&model_uniforms)?;

        // Draw the mesh
        self.draw_mesh_internal(cmd.mesh, cmd.material)
    }

    /// Draw a mesh with identity transform (convenience method).
    ///
    /// Equivalent to `draw(&DrawCommand::identity(mesh, material))`.
    pub fn draw_mesh<V: VertexFormat>(
        &self,
        mesh: &Mesh<V>,
        material: &Material,
    ) -> Result<(), RenderError> {
        self.draw(&DrawCommand::identity(mesh, material))
    }

    /// Internal draw implementation.
    fn draw_mesh_internal<V: VertexFormat>(
        &self,
        mesh: &Mesh<V>,
        material: &Material,
    ) -> Result<(), RenderError> {
        let pass_renderer = self
            .pass_renderer
            .as_ref()
            .ok_or_else(|| RenderError::DrawFailed("Render pass already ended".into()))?;

        // Combine material bind groups with scene bind group
        // Material provides: set 0 (uniforms), optionally set 1 (textures)
        // Renderer provides: set 2 (camera + lights + model)
        let mut bind_groups = material.bind_groups();
        bind_groups.push(self.scene_bind_group);

        let mut desc = GraphicsDrawDesc::new(material.pipeline())
            .triangles(mesh.primitive_count())
            .vertex_buffer(mesh.vertex_buffer)
            .bind_groups(&bind_groups);

        if let Some(ref indices) = mesh.indices {
            desc = desc.index_buffer(indices.buffer);
        }

        pass_renderer
            .draw(&desc)
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    /// Draw with raw GraphicsDrawDesc (escape hatch for custom draw commands).
    pub fn draw_raw(&self, desc: &GraphicsDrawDesc<'_>) -> Result<(), RenderError> {
        let pass_renderer = self
            .pass_renderer
            .as_ref()
            .ok_or_else(|| RenderError::DrawFailed("Render pass already ended".into()))?;

        pass_renderer
            .draw(desc)
            .map_err(|e| RenderError::DrawFailed(e.to_string()))
    }

    /// Draw with mesh shaders (escape hatch for mesh shader pipelines).
    pub fn draw_mesh_shader(&self, desc: &MeshDrawDesc<'_>) -> Result<(), RenderError> {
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
            self.span
                .end_rendering(pass_renderer)
                .map_err(|e| RenderError::RenderPassFailed(e.to_string()))?;
        }
        Ok(())
    }

    /// Access the underlying PassRenderer for advanced operations.
    pub fn pass_renderer(&self) -> Option<&A::PassRenderer> {
        self.pass_renderer.as_ref()
    }
}

impl<A: Api> Drop for RenderPass<'_, A> {
    fn drop(&mut self) {
        if let Some(pass_renderer) = self.pass_renderer.take() {
            // End the pass - errors here are logged but cannot propagate
            let _ = self.span.end_rendering(pass_renderer);
        }
    }
}
