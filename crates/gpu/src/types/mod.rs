// New functional module structure
pub mod primitives;
pub mod device;
pub mod resources;
pub mod rendering;
pub mod shaders;
pub mod commands;
pub mod presentation;
pub mod init;

// pub mod dispatch;

// Re-export everything from new structure
pub use primitives::*;
pub use device::*;
pub use resources::*;
pub use rendering::*;
pub use shaders::*;
pub use commands::*;
pub use presentation::*;
pub use init::*;

// Re-export memory types
pub use crate::allocate::types::MemoryLocation;
