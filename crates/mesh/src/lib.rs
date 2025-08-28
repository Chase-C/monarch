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
//! use monarch_mesh::{VertexFormat, MeshDesc};
//! 
//! // Define your vertex format
//! #[derive(VertexFormat, Copy, Clone)]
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
//! ```

// Core mesh functionality
pub mod mesh;
pub mod desc;
pub mod builder;
pub mod traits;

// Re-export main types for convenience
pub use mesh::Mesh;
pub use desc::{MeshDesc, MeshIndices, MeshUsage, IndexType};
pub use builder::MeshBuilder;
pub use traits::{VertexFormat, VertexAttribute};

// Re-export the derive macro from our nested crate
pub use monarch_mesh_macros::VertexFormat;