//! Mesh abstraction module for type-safe vertex format handling.
//!
//! This module provides type-safe mesh creation and management with compile-time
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

mod bounds;
mod desc;
mod instance;
#[allow(clippy::module_inception)]
mod mesh;
mod traits;

// Re-export main types for convenience
pub use bounds::BoundingSphere;
pub use desc::{IndexType, MeshDesc, MeshIndices, MeshUsage};
pub use instance::MeshInstance;
pub use mesh::{DynamicMesh, IndexData, Mesh, MeshError, StaticMesh, StreamingMesh};
pub use traits::{VertexAttribute, VertexFormat};

// Re-export the derive macro from our nested crate
pub use monarch_rendering_macros::VertexFormat;
