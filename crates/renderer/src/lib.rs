//! High-level rendering frontend for the Monarch game engine.
//!
//! This crate provides a simplified, opinionated interface over `monarch-gpu`,
//! abstracting away low-level details like Swapchain, ResourceManager,
//! and CommandBuffer management while maintaining zero-cost abstractions.
//!
//! # Architecture
//!
//! The crate is built around these main types:
//!
//! - [`Renderer`]: Top-level context that wraps pre-created GPU resources
//! - [`Frame`]: Per-frame command encoding, wrapping a single frame's GPU commands
//! - [`RenderPass`]: Draw command recording within a render pass
//! - [`Camera`]: Camera with projection and view matrix
//!
//! # Bindless Rendering
//!
//! The renderer uses a fully bindless architecture where resources are accessed
//! via descriptor buffers and push constants. Materials are simple shader pipeline
//! wrappers — per-material data is passed via push constants at draw time.
//!
//! # Meshes
//!
//! The [`mesh`] module provides type-safe vertex format handling:
//!
//! - [`mesh::Mesh`]: Type-safe mesh with compile-time vertex format validation
//! - [`mesh::MeshDesc`]: Descriptor for mesh creation
//! - [`mesh::VertexFormat`]: Derive macro for vertex format definition
//!
//! # Escape Hatches
//!
//! Every abstraction provides access to the underlying monarch-gpu types
//! for advanced use cases:
//!
//! - `Renderer::resource_manager()` - Direct ResourceManager access
//! - `Renderer::dispatcher()` - Direct Dispatcher access
//! - `Frame::command_buffer()` - Direct CommandBuffer access
//! - `RenderPass::pass_renderer()` - Direct PassRenderer access
//! - `RenderPass::draw()` - Direct DrawDesc submission

pub mod camera;
pub mod error;
pub mod frame;
pub mod light;
pub mod material;
pub mod mesh;
pub mod render_pass;
pub mod renderer;

// Re-export main types at crate root
pub use camera::{Camera, CameraProjection};
pub use error::{MaterialError, RenderError};
pub use frame::{Frame, RenderPassDesc, SwapchainPassDesc};
pub use material::Material;
pub use light::{
    AmbientLightDesc, DirectionalLightDesc, LightDesc,
    LightingDesc, PointLightDesc, SpotLightDesc,
};
pub use mesh::MeshError;
pub use render_pass::RenderPass;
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
