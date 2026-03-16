mod error;
mod material;
mod primitive;
mod vertex;

#[cfg(feature = "gpu")]
mod loader;
#[cfg(feature = "gpu")]
mod scene;

pub use error::GltfError;
pub use material::{AlphaMode, GltfMaterial};
pub use primitive::PrimitiveData;
pub use vertex::GltfVertex;

#[cfg(feature = "gpu")]
pub use loader::load_gltf_scene;
#[cfg(feature = "gpu")]
pub use scene::{GltfMesh, GltfScene};
