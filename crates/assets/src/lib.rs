//! Lifecycle-managed asset framework for the Monarch game engine.
//!
//! Assets exist in multiple **forms** — typed representations at different
//! locations (persistent storage, CPU memory, GPU memory). The system manages
//! form stores, dirty queues, bridges for transforming between forms, and
//! teardown pipelines for cleanup.
//!
//! # Architecture
//!
//! - [`AssetManager`] — central registry for forms, bridges, and assets
//! - [`Bridge`] — trait for transforming source forms into target forms
//! - [`Teardown`] — trait for cleaning up garbage from form stores
//! - [`Tracked`] — change-detected wrapper with generation counter
//! - [`StorageRef`] / [`FileData`] — file metadata and byte handoff
//! - [`FileWatcher`] — OS file change detection with content hashing

pub mod bridge;
pub mod bridges;
mod builder;
pub mod event;
pub mod file_watcher;
pub mod form_store;
pub mod formats;
mod id;
pub mod image;
pub mod manager;
pub mod status;
pub mod storage;
pub mod teardown;
pub mod tracked;

pub use bridge::{Bridge, DirtyAsset, SyncResult};
pub use bridges::{DecodeQueue, ImageDecodeBridge};
#[cfg(feature = "gpu")]
pub use bridges::{
    GpuTexture, GpuUploadBridge, GpuUploadContext,
    upload_texture_from_pixels,
    GpuBufferTeardown, GpuTextureTeardown,
};
pub use builder::AssetBuilder;
pub use event::{AssetEvent, ReaderId};
pub use file_watcher::FileWatcher;
pub use id::{AssetHandle, AssetId};
pub use image::{PixelFormat, RawImage};
pub use manager::AssetManager;
pub use status::AssetStatus;
pub use storage::{FileData, StorageRef};
pub use teardown::Teardown;
pub use tracked::Tracked;

#[cfg(feature = "gltf")]
pub use formats::gltf::{AlphaMode, GltfError, GltfMaterial, GltfVertex, PrimitiveData};
#[cfg(all(feature = "gltf", feature = "gpu"))]
pub use formats::gltf::{GltfMesh, GltfScene, load_gltf_scene};
