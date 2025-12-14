//! PBR material system following Google Filament's parameterization.
//!
//! This module provides:
//! - Material descriptors ([`desc`]) for defining surface properties
//! - Compiled materials ([`compiled`]) holding GPU resources
//! - Material compiler ([`compiler`]) for shader generation and compilation
//!
//! # Usage
//!
//! ```ignore
//! use monarch_renderer::{Renderer, material::{StandardMaterialDesc, MaterialInput}};
//!
//! // Create a material descriptor
//! let desc = StandardMaterialDesc {
//!     base_color: MaterialInput::Value([0.8, 0.2, 0.2, 1.0]),
//!     roughness: MaterialInput::Value(0.4),
//!     ..Default::default()
//! };
//!
//! // Compile to a GPU-ready material
//! let material = renderer.create_material(&desc.into())?;
//!
//! // Use in rendering
//! render_pass.draw_mesh(&mesh, &material)?;
//! ```

pub mod compiled;
pub mod compiler;
pub mod desc;
pub mod shaders;
pub mod uniforms;

// Re-export commonly used types
pub use compiled::{Material, MaterialModel};
pub use compiler::MaterialCompiler;
pub use desc::{
    AnisotropicMaterialDesc, ClearCoatMaterialDesc, ClothMaterialDesc, MaterialDesc,
    MaterialInput, StandardMaterialDesc, TextureChannel,
};
