use bitflags::bitflags;

use crate::types::{
    resources::{Handle, Shader, Buffer},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PushData {
    pub bytes: smallvec::SmallVec<[u8; 128]>, 
}

impl<T: Copy + 'static> From<&T> for PushData {
    fn from(data: &T) -> Self {
        let slice = unsafe {
            std::slice::from_raw_parts(
                (data as *const T) as *const u8,
                std::mem::size_of::<T>(),
            )
        };
        Self { bytes: slice.into() }
    }
}

/// Complete draw command description for graphics rendering pipeline.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct DrawDesc {
    /// Graphics shader pipeline for shader execution
    pub shader: Handle<Shader>,
    /// Optional root data to be pushed to the shader
    pub push_data: Option<PushData>,
    /// Optional index buffer for indexed rendering
    pub index_buffer: Option<Handle<Buffer>>,
    /// Starting offset in vertex buffer (in vertices, not bytes)
    pub vertex_offset: u32,
    /// Number of indices to iterate over
    pub index_count: u32,
    /// Starting offset in index buffer (in indices, not bytes)
    pub index_offset: u32,
}

/// Descriptor for indirect indexed draw calls with GPU-driven count.
///
/// Used for GPU-driven rendering where draw commands and counts are stored
/// in GPU buffers, typically after GPU culling. Uses `vkCmdDrawIndexedIndirectCount`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IndirectDrawDesc {
    /// Graphics shader pipeline for rendering
    pub shader: Handle<Shader>,
    /// Optional root data to be pushed to the shader
    pub push_data: Option<PushData>,
    /// Buffer containing draw commands (array of DrawIndexedIndirectCommand)
    pub draw_buffer: Handle<Buffer>,
    pub draw_offset: u64,
    /// Buffer containing the actual draw count (single u32)
    pub count_buffer: Handle<Buffer>,
    pub count_offset: u64,
    pub max_draw_count: u32,
    /// Size of each draw command in bytes (typically 20 for DrawIndexedIndirectCommand)
    pub stride: u32,
    /// Optional index buffer for indexed rendering
    pub index_buffer: Option<Handle<Buffer>>,
}

/// Complete draw command description for mesh rendering pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MeshDrawDesc {
    pub shader: Handle<Shader>,
    pub push_data: Option<PushData>,
    pub workgroups: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MeshIndirectDrawDesc {
    pub shader: Handle<Shader>,
    pub push_data: Option<PushData>,
    /// Buffer containing `VkDrawMeshTasksIndirectCommandEXT`.
    pub draw_buffer: Handle<Buffer>,
    pub draw_offset: u64,
    /// Buffer containing u32 count of mesh tasks to launch.
    pub count_buffer: Handle<Buffer>,
    pub count_offset: u64,
    pub max_draw_count: u32,
    /// Standard is 12 bytes (VkDrawMeshTasksIndirectCommandEXT).
    pub stride: u32,
}

/// Descriptor for compute shader dispatch operations.
///
/// Defines how to execute a compute shader, including the number of workgroups
/// and resource bindings for data processing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComputeDispatchDesc {
    pub shader: Handle<Shader>,
    pub push_data: Option<PushData>,
    pub workgroups: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComputeIndirectDispatchDesc {
    pub shader: Handle<Shader>,
    pub push_data: Option<PushData>,
    pub indirect_buffer: Handle<Buffer>,
    pub indirect_offset: u64,
}

bitflags! {
    /// Defines which parts of the GPU pipeline are producing or consuming data.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct BarrierStage: u32 {
        const Transfer           = 1 << 0;
        const VertexInput        = 1 << 1;
        const VertexShader       = 1 << 2;
        const FragmentShader     = 1 << 3;
        const FragmentTests      = 1 << 4;
        const ColorOut           = 1 << 5;
        const MeshShader         = 1 << 6;
        const TaskShader         = 1 << 7;
        const ComputeShader      = 1 << 8;
        const RayTracing         = 1 << 9;
        const AccelerationStruct = 1 << 10;
        const DrawIndirect       = 1 << 11;
        const Host               = 1 << 12;
        const AllCommands        = 1 << 13;
        const PreRaster          = 1 << 14;
        const AllGraphics        = 1 << 15;
    }
}

bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct BarrierHazard: u32 {
        const IndirectCommands = 1 << 0;
        const Descriptors      = 1 << 1;
        const DepthStencil     = 1 << 2;
    }
}

/// Barrier descriptor for GPU synchronization.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BarrierDesc {
    /// Pipeline stage that happens before the barrier
    pub src_stage: BarrierStage,
    /// Pipeline stage that happens after the barrier
    pub dst_stage: BarrierStage,
    /// Special cache invalidation flags
    pub hazard_mask: BarrierHazard,
}

impl Default for BarrierDesc {
    fn default() -> Self {
        Self {
            src_stage: BarrierStage::empty(),
            dst_stage: BarrierStage::empty(),
            hazard_mask: BarrierHazard::empty(),
        }
    }
}
