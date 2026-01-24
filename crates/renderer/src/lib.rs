//! High-level rendering frontend for the Monarch game engine.
//!
//! This crate provides a simplified, opinionated interface over `monarch-gpu`,
//! abstracting away low-level details like Device, Swapchain, ResourceManager,
//! and Span management while maintaining zero-cost abstractions.
//!
//! # Architecture
//!
//! The crate is built around these main types:
//!
//! - [`Renderer`]: Top-level context that owns GPU resources and handles initialization
//! - [`Frame`]: Per-frame command encoding, wrapping a single frame's GPU commands
//! - [`RenderPass`]: Draw command recording within a render pass
//! - [`Camera`]: Camera with projection and view matrix
//!
//! # Materials
//!
//! The material system follows Google Filament's PBR parameterization:
//!
//! - [`MaterialDesc`]: Unified descriptor enum for all material types
//! - [`StandardMaterialDesc`]: Core PBR model (metallic/roughness workflow)
//! - [`ClearCoatMaterialDesc`]: Standard + clear coat layer
//! - [`AnisotropicMaterialDesc`]: Standard + directional roughness
//! - [`ClothMaterialDesc`]: Specialized fabric model
//! - [`MaterialInput`]: Parameters can be constant values or texture samples
//! - [`Material`]: Compiled material with GPU resources (created via `Renderer::create_material`)
//!
//! # Meshes
//!
//! The [`mesh`] module provides type-safe vertex format handling:
//!
//! - [`mesh::Mesh`]: Type-safe mesh with compile-time vertex format validation
//! - [`mesh::MeshDesc`]: Builder for mesh creation
//! - [`mesh::VertexFormat`]: Derive macro for vertex format definition
//!
//! # Escape Hatches
//!
//! Every abstraction provides access to the underlying monarch-gpu types
//! for advanced use cases:
//!
//! - `Renderer::resource_manager()` - Direct ResourceManager access
//! - `Renderer::dispatcher()` - Direct Dispatcher access
//! - `Frame::span()` - Direct Span access
//! - `RenderPass::pass_renderer()` - Direct PassRenderer access
//! - `RenderPass::draw_raw()` - Raw GraphicsDrawDesc submission
//! - `RenderPass::draw_mesh_shader()` - Mesh shader pipeline submission

pub mod camera;
pub mod error;
pub mod frame;
pub mod gpu_driven;
pub mod light;
pub mod material;
pub mod mesh;
pub mod render_pass;
pub mod renderer;

// Re-export main types at crate root
pub use camera::{Camera, CameraProjection};
pub use error::{MaterialError, RenderError};
pub use frame::{Frame, RenderPassDesc, SwapchainPassDesc};
pub use material::{
    AnisotropicMaterialDesc, ClearCoatMaterialDesc, ClothMaterialDesc, Material, MaterialCompiler,
    MaterialDesc, MaterialInput, MaterialModel, StandardMaterialDesc, TextureChannel,
};
pub use light::{
    AmbientLightDesc, CameraUniforms, DirectionalLightDesc, LightArrayUniforms, LightDesc,
    LightingDesc, ModelUniforms, PointLightDesc, SpotLightDesc, MAX_LIGHTS,
};
pub use mesh::MeshError;
pub use render_pass::{DrawCommand, RenderPass};
pub use renderer::{DefaultRenderer, Renderer, RendererDesc};

// Re-export commonly used types from monarch-gpu for convenience
pub use monarch_gpu::{
    Api,
    types::{
        primitives::Extent2D,
        presentation::PresentMode,
        rendering::{DrawArea, ImageFormat},
    },
};
