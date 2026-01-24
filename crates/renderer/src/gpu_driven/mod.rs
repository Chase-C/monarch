//! GPU-driven rendering infrastructure.
//!
//! This module provides types and utilities for GPU-driven (indirect) rendering
//! with frustum culling and bindless resources.
//!
//! # Overview
//!
//! GPU-driven rendering moves work from the CPU to the GPU:
//! - Draw calls are recorded in buffers and dispatched via indirect commands
//! - Frustum culling runs as a compute shader, filtering visible objects
//! - Materials and textures are accessed via bindless indices
//! - BDA (Buffer Device Address) provides pointer-like buffer access in shaders
//!
//! # Types
//!
//! - [`DrawData`]: Per-draw instance data (transform/material indices)
//! - [`SceneDataGpu`]: Camera, frustum planes, and BDA pointers
//! - [`DrawIndexedIndirectCommand`]: Vulkan-compatible indirect command
//! - [`BoundingSphere`]: Bounds for frustum culling
//! - [`MaterialGpu`]: GPU-friendly material representation
//!
//! # Managers
//!
//! - [`IndirectCommandManager`]: Manages buffers for indirect draw calls
//! - [`DrawCommandBuilder`]: Helper for building draw command batches
//!
//! # Culling
//!
//! - [`FrustumCullingPass`]: GPU compute pass for frustum culling
//! - [`CullingPass`]: Trait for extensible culling strategies

mod culling;
mod indirect;
mod types;

pub use culling::*;
pub use indirect::*;
pub use types::*;
