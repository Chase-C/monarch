//! Minimal material module.
//!
//! A material is a compiled shader pipeline with optional push constant data.
//! Users create materials directly from pipeline handles.

pub mod compiled;

pub use compiled::Material;
