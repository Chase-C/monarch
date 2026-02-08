//! Light descriptors and GPU uniform types.
//!
//! This module provides physically-based light definitions following
//! Google Filament's direct lighting model. Supports three light types:
//!
//! - **Directional**: Parallel rays (sun, moon), intensity in lux
//! - **Point**: Omnidirectional with falloff (bulbs), intensity in candela
//! - **Spot**: Point with cone restriction (flashlights), intensity in candela
//!
//! # Example
//!
//! ```ignore
//! use monarch_rendering::light::*;
//!
//! // Create a sun light
//! let sun = DirectionalLightDesc::default()
//!     .direction([-0.3, -1.0, -0.2])
//!     .intensity(80_000.0);
//!
//! // Create a fill point light
//! let fill = PointLightDesc::default()
//!     .position([2.0, 1.5, 3.0])
//!     .color([1.0, 0.9, 0.8])
//!     .intensity(400.0)
//!     .radius(8.0);
//!
//! // Set lighting for the frame
//! let lights = [sun.into(), fill.into()];
//! frame.set_lighting(&LightingDesc::new(&lights))?;
//! ```

mod desc;
mod uniforms;

pub use desc::*;
pub use uniforms::{
    CameraUniforms, GpuLight, LightArrayUniforms, LightType, ModelUniforms, MAX_LIGHTS,
};
