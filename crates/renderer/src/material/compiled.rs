use monarch_gpu::{Buffer, Handle, Shader};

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
    material_buffer: Handle<Buffer>,

    /// Which material model this uses.
    model: MaterialModel,
}

impl Material {
    /// Create a new compiled material (internal use by MaterialCompiler).
    pub(crate) fn new(
        pipeline: Handle<Shader>,
        material_buffer: Handle<Buffer>,
        model: MaterialModel,
    ) -> Self {
        Self {
            pipeline,
            material_buffer,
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
            material_buffer: Handle::default(),
            model: MaterialModel::Standard,
        }
    }

    /// Get the graphics pipeline handle.
    pub fn pipeline(&self) -> Handle<Shader> {
        self.pipeline
    }

    /// Get the uniform buffer handle.
    pub fn material_buffer(&self) -> Handle<Buffer> {
        self.material_buffer
    }

    /// Get the material model type.
    pub fn model(&self) -> MaterialModel {
        self.model
    }
}
