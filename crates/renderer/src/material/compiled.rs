//! Compiled material holding GPU resources.

use monarch_gpu::{BindGroup, Buffer, Handle, Shader};

/// Which material model this compiled material uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialModel {
    /// Standard PBR (metallic/roughness workflow).
    Standard,
    /// Standard + clear coat layer.
    ClearCoat,
    /// Standard + anisotropic roughness.
    Anisotropic,
    /// Cloth/fabric specialized model.
    Cloth,
}

/// A compiled material ready for GPU rendering.
///
/// Created by [`Renderer::create_material()`](crate::Renderer::create_material)
/// from a material descriptor. Holds all GPU resources needed for rendering:
/// pipeline, uniform buffer, and bind groups.
///
/// # Resource Lifetime
///
/// The Material owns handles to GPU resources. These resources remain valid
/// as long as the ResourceManager that created them exists.
pub struct Material {
    /// Graphics pipeline (includes pipeline layout).
    pipeline: Handle<Shader>,

    /// Uniform buffer containing material constants.
    uniform_buffer: Handle<Buffer>,

    /// Bind group for material uniforms (set 0).
    uniform_bind_group: Handle<BindGroup>,

    /// Bind group for material textures (set 1), if any textures are used.
    texture_bind_group: Option<Handle<BindGroup>>,

    /// Which material model this uses.
    model: MaterialModel,
}

impl Material {
    /// Create a new compiled material (internal use by MaterialCompiler).
    pub(crate) fn new(
        pipeline: Handle<Shader>,
        uniform_buffer: Handle<Buffer>,
        uniform_bind_group: Handle<BindGroup>,
        texture_bind_group: Option<Handle<BindGroup>>,
        model: MaterialModel,
    ) -> Self {
        Self {
            pipeline,
            uniform_buffer,
            uniform_bind_group,
            texture_bind_group,
            model,
        }
    }

    /// Create a material from a raw pipeline handle.
    ///
    /// This is an escape hatch for custom shaders that don't use the PBR material system.
    /// The resulting material has no uniform buffer or bind groups - the caller is responsible
    /// for binding any required resources via `draw_raw()`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let pipeline = resource_manager.create_pipeline(&pipeline_desc)?;
    /// let material = Material::from_pipeline(pipeline);
    /// ```
    pub fn from_pipeline(pipeline: Handle<Shader>) -> Self {
        Self {
            pipeline,
            // Use sentinel values - these won't be used when drawing with this material
            // since the caller should use draw_raw() instead
            uniform_buffer: Handle::default(),
            uniform_bind_group: Handle::default(),
            texture_bind_group: None,
            model: MaterialModel::Standard,
        }
    }

    /// Create a material from a pipeline and bind groups.
    ///
    /// This is an escape hatch for custom shaders with their own bind group setup.
    /// Use this when you have a custom pipeline with specific bind group requirements.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let pipeline = resource_manager.create_pipeline(&pipeline_desc)?;
    /// let bind_group = resource_manager.create_bind_group(&bind_group_desc)?;
    /// let material = Material::with_bind_groups(pipeline, vec![bind_group]);
    /// ```
    pub fn with_bind_groups(
        pipeline: Handle<Shader>,
        bind_groups: Vec<Handle<BindGroup>>,
    ) -> Self {
        let (uniform_bind_group, texture_bind_group) = match bind_groups.len() {
            0 => (Handle::default(), None),
            1 => (bind_groups[0], None),
            _ => (bind_groups[0], Some(bind_groups[1])),
        };

        Self {
            pipeline,
            uniform_buffer: Handle::default(),
            uniform_bind_group,
            texture_bind_group,
            model: MaterialModel::Standard,
        }
    }

    /// Get the graphics pipeline handle.
    pub fn pipeline(&self) -> Handle<Shader> {
        self.pipeline
    }

    /// Get the uniform buffer handle.
    pub fn uniform_buffer(&self) -> Handle<Buffer> {
        self.uniform_buffer
    }

    /// Get all bind groups for this material.
    ///
    /// Returns a vector containing:
    /// - Set 0: Material uniforms
    /// - Set 1: Material textures (if any)
    pub fn bind_groups(&self) -> Vec<Handle<BindGroup>> {
        let mut groups = vec![self.uniform_bind_group];
        if let Some(tex_bg) = self.texture_bind_group {
            groups.push(tex_bg);
        }
        groups
    }

    /// Get the material model type.
    pub fn model(&self) -> MaterialModel {
        self.model
    }
}
