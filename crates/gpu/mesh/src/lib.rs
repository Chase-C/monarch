//! # Monarch Mesh
//! 
//! High-level mesh abstraction for the monarch-gpu graphics library.
//! 
//! This crate provides type-safe mesh creation and management with compile-time
//! vertex format validation. Meshes are parameterized by their vertex format
//! to prevent GPU pipeline compatibility issues at compile time.
//! 
//! ## Features
//! 
//! - **Type-safe vertex formats** - Use `#[derive(VertexFormat)]` for compile-time layout generation
//! - **Zero-cost abstractions** - Minimal runtime overhead with compile-time guarantees  
//! - **Flexible mesh types** - Static, dynamic, and streaming mesh variants
//! - **Builder patterns** - Ergonomic API consistent with monarch-gpu style
//! - **Index optimization** - Automatic 16-bit vs 32-bit index selection
//! 
//! ## Basic Usage
//! 
//! ```rust,no_run
//! use monarch_mesh::{VertexFormat, MeshDesc, MeshBuilder};
//! 
//! // Define your vertex format
//! #[derive(VertexFormat)]
//! struct Vertex {
//!     #[vertex(location = 0)]
//!     position: [f32; 3],
//!     #[vertex(location = 1)]
//!     normal: [f32; 3],
//!     #[vertex(location = 2)]
//!     uv: [f32; 2],
//! }
//! 
//! // Create a mesh description
//! let mesh_desc = MeshDesc::default()
//!     .debug_name("my_mesh")
//!     .vertices(vec![
//!         Vertex { position: [-1.0, -1.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.0, 1.0] },
//!         Vertex { position: [1.0, -1.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [1.0, 1.0] },
//!         Vertex { position: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.5, 0.0] },
//!     ]);
//! 
//! // Or use the builder for procedural generation
//! let cube_mesh = MeshBuilder::<Vertex>::new()
//!     .vertices(generate_cube_vertices())
//!     .indices(generate_cube_indices())
//!     .build();
//! ```
//! 
//! ## Integration with monarch-gpu
//! 
//! The mesh system integrates seamlessly with monarch-gpu's resource management:
//! 
//! ```rust,no_run
//! // Create mesh on GPU (placeholder - not yet implemented)
//! // let mesh_handle = resource_manager.create_mesh(&mesh_desc)?;
//! 
//! // Use in rendering (placeholder - not yet implemented)  
//! // frame.draw_mesh(&MeshDrawDesc::new(mesh_handle, shader))?;
//! ```

pub mod vertex_format;
pub mod mesh;
pub mod desc;
pub mod builder;

// Re-export main types for convenience
pub use vertex_format::{VertexFormat, VertexAttribute};
pub use mesh::{Mesh, StaticMesh, DynamicMesh, StreamingMesh, MeshError};
pub use desc::{MeshDesc, MeshIndices, MeshUsage, IndexType};
pub use builder::MeshBuilder;

// AIDEV-NOTE: Re-export the derive macro from the vertex-format-macro crate
pub use monarch_vertex_format_macro::VertexFormat;

// AIDEV-NOTE: Also re-export at top level for convenience
pub use vertex_format::VertexFormatDerive;

#[doc(hidden)]
fn generate_cube_vertices() -> Vec<[f32; 3]> {
    // AIDEV-NOTE: Placeholder for documentation example
    vec![]
}

#[doc(hidden)]  
fn generate_cube_indices() -> Vec<u32> {
    // AIDEV-NOTE: Placeholder for documentation example
    vec![]
}