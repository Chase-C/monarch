// New organized module structure
pub mod primitives;
pub mod graphics;
pub mod descriptors;
pub mod handles;
pub mod surface;

// Legacy modules - kept for backwards compatibility (commented out module)
//pub mod dispatch;

// Re-export everything from new structure
pub use primitives::*;
pub use graphics::*;  
pub use descriptors::*;
pub use handles::*;
pub use surface::*;

// Re-export memory types
pub use crate::allocate::types::MemoryLocation;
