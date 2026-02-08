//! Rendering utilities for the Monarch game engine.
//!
//! This crate provides composable rendering utilities designed to work
//! directly with `monarch-gpu`. Users combine these building blocks
//! with the low-level GPU API for full control over their rendering pipeline.
//!
//! # Modules
//!
//! - [`camera`]: Camera with projection and view matrix
//! - [`light`]: Physically-based light descriptors and GPU uniform types
//! - [`material`]: Compiled shader pipeline wrapper
//! - [`mesh`]: Type-safe vertex format handling and mesh creation
//!
//! # Meshes
//!
//! The [`mesh`] module provides type-safe mesh creation:
//!
//! - [`mesh::MeshDesc`]: Descriptor for mesh creation (call `.build(rm)` to create)
//! - [`mesh::Mesh`]: Type-safe mesh with compile-time vertex format validation
//! - [`mesh::VertexFormat`]: Derive macro for vertex format definition

pub mod camera;
pub mod light;
pub mod material;
pub mod mesh;

pub use camera::{Camera, CameraError, CameraProjection};
pub use material::Material;
pub use light::{
    AmbientLightDesc, DirectionalLightDesc, LightDesc,
    LightError, LightingDesc, PointLightDesc, SpotLightDesc,
};
pub use mesh::{MeshError, MeshInstance};
