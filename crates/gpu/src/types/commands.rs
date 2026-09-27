use bitflags::bitflags;

use crate::types::{
    primitives::DispatcherTag,
    resources::{Buffer, Handle, Semaphore, Shader, Texture},
};

/// Completed GPU interval for one command buffer. Frame numbers are dispatcher-local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuTiming {
    pub frame: u64,
    pub duration: std::time::Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PushData {
    pub bytes: smallvec::SmallVec<[u8; 128]>,
}

/// Canonical safe conversion for push-constant structs.
impl<T: Copy + 'static> From<&T> for PushData {
    fn from(data: &T) -> Self {
        let slice = unsafe { std::slice::from_raw_parts((data as *const T) as *const u8, std::mem::size_of::<T>()) };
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

// ============================================================================
// Indirect Command Buffer Structs
// ============================================================================
//
// These structs define GPU buffer layouts for indirect draw/dispatch commands.
// They match the Vulkan specification exactly and can be used directly when
// populating indirect command buffers.

/// GPU buffer layout for indexed indirect draw commands.
///
/// Matches `VkDrawIndexedIndirectCommand` exactly (20 bytes).
/// Use this struct when populating buffers for `IndirectDrawDesc`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IndirectDrawIndexedCommand {
    pub index_count: u32,
    pub instance_count: u32,
    pub first_index: u32,
    pub vertex_offset: i32,
    pub first_instance: u32,
}

/// GPU buffer layout for indirect mesh shader dispatch commands.
///
/// Matches `VkDrawMeshTasksIndirectCommandEXT` exactly (12 bytes).
/// Use this struct when populating buffers for `MeshIndirectDrawDesc`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IndirectMeshDrawCommand {
    pub group_count_x: u32,
    pub group_count_y: u32,
    pub group_count_z: u32,
}

/// GPU buffer layout for indirect compute dispatch commands.
///
/// Matches `VkDispatchIndirectCommand` exactly (12 bytes).
/// Use this struct when populating buffers for `ComputeIndirectDispatchDesc`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IndirectDispatchCommand {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

bitflags! {
    /// Defines which parts of the GPU pipeline are producing or consuming data.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct PipelineStage: u32 {
        const Transfer           = 1 << 0;
        const Indirect           = 1 << 1;
        const ComputeShader      = 1 << 2;
        const TaskShader         = 1 << 3;
        const MeshShader         = 1 << 4;
        const VertexInput        = 1 << 5;
        const VertexShader       = 1 << 6;
        const FragmentShader     = 1 << 7;
        const FragmentTests      = 1 << 8;
        const ColorOut           = 1 << 9;
        const RayTracing         = 1 << 10;
        const AccelerationStruct = 1 << 11;
        const Host               = 1 << 12;

        const AllGeometry   = Self::TaskShader.bits() | Self::MeshShader.bits() | Self::VertexInput.bits() | Self::VertexShader.bits();
        const AllFragment   = Self::FragmentShader.bits() | Self::FragmentTests.bits() | Self::ColorOut.bits();
        const AllGraphics   = Self::AllGeometry.bits() | Self::AllFragment.bits() | Self::Indirect.bits();
        const AllCompute    = Self::ComputeShader.bits() | Self::Indirect.bits();
        const AllRayTracing = Self::RayTracing.bits() | Self::AccelerationStruct.bits() | Self::Indirect.bits();
        const AllShaders    = Self::ComputeShader.bits() | Self::TaskShader.bits() | Self::MeshShader.bits() | Self::VertexShader.bits() | Self::FragmentShader.bits() | Self::RayTracing.bits();
        const AllCommands   = Self::AllGraphics.bits() | Self::AllCompute.bits() | Self::AllRayTracing.bits() | Self::Transfer.bits() | Self::Host.bits();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BarrierDesc {
    pub barrier_type: BarrierType,
    pub src_stage: PipelineStage,
    pub dst_stage: PipelineStage,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BarrierType {
    Global {
        src_access: MemoryAccess,
        dst_access: MemoryAccess,
    },
    Buffer {
        buffer: Handle<Buffer>,
        src_access: MemoryAccess,
        dst_access: MemoryAccess,
        queue_transfer: Option<QueueTransfer>,
    },
    Image {
        texture: Handle<Texture>,
        old_layout: ImageLayout,
        new_layout: ImageLayout,
        queue_transfer: Option<QueueTransfer>,
    },
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum MemoryAccess {
    None,
    Read,
    Write,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum ImageLayout {
    Undefined,
    General,
    ColorAttachment,
    DepthStencilAttachment,
    DepthStencilReadOnly,
    ShaderReadOnly,
    TransferSrc,
    TransferDst,
    Present,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QueueTransfer {
    pub src_queue: DispatcherTag,
    pub dst_queue: DispatcherTag,
    pub semaphore: Handle<Semaphore>,
}

impl Default for BarrierDesc {
    fn default() -> Self {
        Self {
            barrier_type: BarrierType::Global {
                src_access: MemoryAccess::Read,
                dst_access: MemoryAccess::Read,
            },
            src_stage: PipelineStage::empty(),
            dst_stage: PipelineStage::empty(),
        }
    }
}
