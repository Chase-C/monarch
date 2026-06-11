// New functional module structure
pub mod commands;
pub mod device;
pub mod errors;
pub mod init;
pub mod presentation;
pub mod primitives;
pub mod rendering;
pub mod resources;
pub mod shaders;

// Re-export everything from new structure
pub use commands::*;
pub use device::*;
pub use errors::*;
pub use init::*;
pub use presentation::*;
pub use primitives::*;
pub use rendering::*;
pub use resources::*;
pub use shaders::*;

// Re-export memory types
pub use crate::allocate::types::MemoryLocation;
