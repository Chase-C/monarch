//! Mesh instance with per-instance transform and GPU model buffer helpers.

use glam::Mat4;
use monarch_gpu::{self as gpu, Buffer, Handle, traits::ResourceManager};

use super::mesh::{Mesh, MeshError};
use super::traits::VertexFormat;

/// GPU representation of per-instance model data.
///
/// 128 bytes, std140 layout.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct GpuModel {
    model: [[f32; 4]; 4],
    normal_matrix: [[f32; 4]; 4],
}

impl Default for GpuModel {
    fn default() -> Self {
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        Self {
            model: identity,
            normal_matrix: identity,
        }
    }
}

impl GpuModel {
    fn from_transform(transform: Mat4) -> Self {
        Self {
            model: transform.to_cols_array_2d(),
            normal_matrix: transform.inverse().transpose().to_cols_array_2d(),
        }
    }
}

/// A mesh paired with a world-space transform.
///
/// Provides helpers to create and update the GPU model buffer
/// so users don't need to manually manage storage buffers.
#[derive(Debug, Clone)]
pub struct MeshInstance<V: VertexFormat> {
    pub mesh: Mesh<V>,
    pub transform: Mat4,
}

impl<V: VertexFormat> MeshInstance<V> {
    /// Create an instance at the identity transform.
    pub fn new(mesh: Mesh<V>) -> Self {
        Self {
            mesh,
            transform: Mat4::IDENTITY,
        }
    }

    /// Set the transform (builder-style).
    pub fn with_transform(
        mut self,
        transform: Mat4,
    ) -> Self {
        self.transform = transform;
        self
    }

    /// Set the transform in place.
    pub fn set_transform(
        &mut self,
        transform: Mat4,
    ) {
        self.transform = transform;
    }

    /// Create a storage buffer containing this instance's model data.
    ///
    /// Returns the buffer handle and its device address for use in push constants.
    pub fn create_model_buffer(
        &self,
        rm: &mut impl ResourceManager,
    ) -> Result<(Handle<Buffer>, u64), MeshError> {
        let gpu_model = GpuModel::from_transform(self.transform);
        let buffer = rm
            .create_buffer(&gpu::BufferDesc {
                debug_name: Some("model".to_string()),
                size: std::mem::size_of::<GpuModel>(),
                usage: gpu::BufferUsage::Storage,
                location: gpu::MemoryLocation::CpuToGpu,
                ..Default::default()
            })
            .map_err(|e| MeshError::ModelBufferCreation(e.to_string()))?;
        rm.copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
            slice: std::slice::from_ref(&gpu_model),
            buffer,
            offset: 0,
        })
        .map_err(|e| MeshError::ModelUpload(e.to_string()))?;
        let gpu_ptr = rm
            .buffer_gpu_ptr(buffer)
            .map_err(|e| MeshError::GpuAddress(e.to_string()))?;
        Ok((buffer, gpu_ptr))
    }

    /// Re-upload this instance's model data to an existing buffer.
    pub fn update_model_buffer(
        &self,
        rm: &impl ResourceManager,
        buffer: Handle<Buffer>,
    ) -> Result<(), MeshError> {
        let gpu_model = GpuModel::from_transform(self.transform);
        rm.copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
            slice: std::slice::from_ref(&gpu_model),
            buffer,
            offset: 0,
        })
        .map_err(|e| MeshError::ModelUpload(e.to_string()))
    }

    /// Get the device address of the vertex buffer.
    pub fn vertex_gpu_ptr(
        &self,
        rm: &mut impl ResourceManager,
    ) -> Result<u64, MeshError> {
        rm.buffer_gpu_ptr(self.mesh.vertex_buffer)
            .map_err(|e| MeshError::GpuAddress(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gpu_model_size() {
        assert_eq!(std::mem::size_of::<GpuModel>(), 128);
    }
}
