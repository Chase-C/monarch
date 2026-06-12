//! Monarch Game Development Library
//!
//! A high-performance game development platform built in Rust.
//!
//! # Modules
//! - [`tasks`] - Task system with sequential/parallel composition (feature: `tasks`)
//! - [`gpu`] - Vulkan-based graphics API abstraction (feature: `gpu`)
//! - [`rendering`] - High-level rendering frontend (feature: `rendering`)

/// Task system with sequential/parallel composition macros and event loop.
#[cfg(feature = "tasks")]
pub mod tasks {
    pub use monarch_tasks::*;
}

/// GPU abstraction layer with Vulkan backend.
#[cfg(feature = "gpu")]
pub mod gpu {
    pub use monarch_gpu::*;
}

/// High-level rendering frontend with mesh, material, and camera abstractions.
#[cfg(feature = "rendering")]
pub mod rendering {
    pub use monarch_rendering::*;
}

/// Asset loading and GPU upload utilities.
#[cfg(feature = "assets")]
pub mod assets {
    pub use monarch_assets::*;
}
