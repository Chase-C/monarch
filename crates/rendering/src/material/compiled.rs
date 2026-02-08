use monarch_gpu::{Handle, Shader};

/// A compiled material ready for GPU rendering.
///
/// Wraps a graphics shader pipeline handle. In the bindless architecture,
/// per-material data is passed via push constants rather than bind groups.
///
/// # Example
///
/// ```ignore
/// let pipeline = resource_manager.create_shader(&shader_desc)?;
/// let material = Material::from_pipeline(pipeline);
/// ```
pub struct Material {
    /// Graphics pipeline (includes pipeline layout).
    pipeline: Handle<Shader>,
}

impl Material {
    /// Create a material from a pipeline handle.
    ///
    /// The caller is responsible for binding any required resources
    /// via push constants when issuing draw calls.
    pub fn from_pipeline(pipeline: Handle<Shader>) -> Self {
        Self { pipeline }
    }

    /// Get the graphics pipeline handle.
    pub fn pipeline(&self) -> Handle<Shader> {
        self.pipeline
    }
}
