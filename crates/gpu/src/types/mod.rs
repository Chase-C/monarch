// New organized module structure
pub mod core;
pub mod graphics;
pub mod descriptors;
pub mod handles;
pub mod surface;

// Legacy modules - kept for backwards compatibility (commented out module)
//pub mod dispatch;

// Re-export everything from new structure
pub use core::*;
pub use graphics::*;  
pub use descriptors::*;
pub use handles::*;
pub use surface::*;
