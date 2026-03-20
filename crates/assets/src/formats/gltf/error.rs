use thiserror::Error;

/// Errors that can occur during glTF scene loading.
#[derive(Debug, Error)]
pub enum GltfError {
    #[error("glTF import failed: {0}")]
    Import(#[from] gltf::Error),

    #[error("primitive missing required position data")]
    MissingPositions,

    #[error("mesh creation failed: {0}")]
    MeshBuild(#[from] monarch_rendering::mesh::MeshError),

    #[error("unsupported image source: embedded images not yet supported")]
    UnsupportedImageSource,
}
