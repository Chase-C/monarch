use std::fmt::Debug;

use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemoryLocation {
    GpuOnly,
    CpuToGpu,
    GpuToCpu,
}


#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AllocationScheme<Buffer, Texture> {
    DedicatedBuffer(Buffer),
    DedicatedImage(Texture),
    ManagedBuffer(Buffer),
    ManagedImage(Texture),
}

impl<Buffer, Texture> AllocationScheme<Buffer, Texture> {
    pub fn is_dedicated(&self) -> bool {
        matches!(self, Self::DedicatedBuffer(_) | Self::DedicatedImage(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemoryLayout {
    Linear,
    Tiled,
}

pub trait DeviceMemoryRequirements {
    fn size(&self) -> u32;
    fn alignment(&self) -> u32;
}

#[derive(Clone, Copy, Debug)]
pub struct AllocationCreateDesc<'a, Buffer, Texture> {
    // Name of the allocation, for tracking and debugging purposes
    pub name: &'a str,
    // Location where the memory allocation should be stored
    pub location: MemoryLocation,
    // If the resource is linear (buffer / linear texture) or a regular (tiled) texture.
    pub layout: MemoryLayout,
    // Determines how this allocation should be managed.
    pub scheme: AllocationScheme<Buffer, Texture>,
}

pub type Alignment = u32;
/// Key for block heaps: (location, alignment, memory_type_index)
/// Including memory_type ensures buffers with different memory requirements
/// don't share incompatible memory blocks.
pub type HeapType = (MemoryLocation, Alignment, u32);

// Wrapper type to only mark a raw pointer [`Send`] + [`Sync`] without having to
// mark the entire [`Allocation`] as such, instead relying on the compiler to
// auto-implement this or fail if fields are added that violate this constraint
#[derive(Clone, Copy, Debug)]
pub struct SendSyncPtr(pub std::ptr::NonNull<std::ffi::c_void>);
// Sending is fine because mapped_ptr does not change based on the thread we are in
unsafe impl Send for SendSyncPtr {}
// Sync is also okay because Sending &Allocation is safe: a mutable reference
// to the data in mapped_ptr is never exposed while `self` is immutably borrowed.
// In order to break safety guarantees, the user needs to `unsafe`ly dereference
// `mapped_ptr` themselves.
unsafe impl Sync for SendSyncPtr {}

pub trait DeviceMemory: Copy {
    fn mapped_ptr(&self) -> Option<SendSyncPtr>;
}

pub trait DeviceAllocator {
    type Memory: DeviceMemory + Debug;
    type MemoryRequirements: DeviceMemoryRequirements + Copy + Debug;
    type MemoryType: Copy + Debug + std::hash::Hash + Eq + Into<u32>;

    type Buffer;
    type Texture;

    fn memory_requirements(
        &self,
        scheme: &AllocationScheme<Self::Buffer, Self::Texture>,
    ) -> Self::MemoryRequirements;

    fn memory_type_for_usage(
        &self,
        requirements: Self::MemoryRequirements,
        location: MemoryLocation,
    ) -> Option<Self::MemoryType>;

    fn allocate(
        &self,
        size: u32,
        memory_type: Self::MemoryType,
        scheme: &AllocationScheme<Self::Buffer, Self::Texture>,
        mapped: bool,
    ) -> Result<Self::Memory, AllocationError>;

    fn free(
        &self,
        memory: Self::Memory,
    );
}

// The sizes of the memory blocks that the allocator will create.
//
// Useful for tuning the allocator to your application's needs. For example most games will be fine with the default
// values, but eg. an app might want to use smaller block sizes to reduce the amount of memory used.
//
// Clamped between 4MB and 256MB, and rounds up to the nearest multiple of 4MB for alignment reasons.
#[derive(Clone, Copy, Debug)]
pub struct AllocationSizes {
    // The size of the memory blocks that will be created for the GPU only memory type.
    // Defaults to 256MB.
    pub device_memblock_size: u32,
    // The size of the memory blocks that will be created for the CPU visible memory types.
    // Defaults to 64MB.
    pub host_memblock_size: u32,
}

impl AllocationSizes {
    pub fn new(
        device_memblock_size: u32,
        host_memblock_size: u32,
    ) -> Self {
        const FOUR_MB: u32 = 4 * 1024 * 1024;
        const TWO_HUNDRED_AND_FIFTY_SIX_MB: u32 = 256 * 1024 * 1024;

        let mut device_memblock_size = device_memblock_size.clamp(FOUR_MB, TWO_HUNDRED_AND_FIFTY_SIX_MB);
        let mut host_memblock_size = host_memblock_size.clamp(FOUR_MB, TWO_HUNDRED_AND_FIFTY_SIX_MB);

        if !device_memblock_size.is_multiple_of(FOUR_MB) {
            let val = device_memblock_size / FOUR_MB + 1;
            device_memblock_size = val * FOUR_MB;
            log::warn!(
                "Device memory block size must be a multiple of 4MB, clamping to {}MB",
                device_memblock_size / 1024 / 1024
            )
        }

        if !host_memblock_size.is_multiple_of(FOUR_MB) {
            let val = host_memblock_size / FOUR_MB + 1;
            host_memblock_size = val * FOUR_MB;
            log::warn!(
                "Host memory block size must be a multiple of 4MB, clamping to {}MB",
                host_memblock_size / 1024 / 1024
            )
        }

        Self {
            device_memblock_size,
            host_memblock_size,
        }
    }

    pub fn memblock_size_for_location(
        &self,
        location: MemoryLocation,
    ) -> u32 {
        match location {
            MemoryLocation::GpuOnly => self.device_memblock_size,
            _ => self.host_memblock_size,
        }
    }
}

impl Default for AllocationSizes {
    fn default() -> Self {
        Self {
            device_memblock_size: 256 * 1024 * 1024,
            host_memblock_size: 64 * 1024 * 1024,
        }
    }
}

#[derive(Error, Debug)]
pub enum AllocationError {
    #[error("Out of memory")]
    OutOfMemory,
    #[error("Failed to map memory: {0}")]
    FailedToMap(String),
    #[error("No compatible memory type available")]
    NoCompatibleMemoryTypeFound,
    #[error("Invalid AllocationCreateDesc")]
    InvalidAllocationCreateDesc,
    #[error("Invalid AllocatorCreateDesc {0}")]
    InvalidAllocatorCreateDesc(String),
    #[error("Invalid Allocation")]
    InvalidAllocation,
    #[error("Internal error: {0}")]
    Internal(String),
    #[error("Initial `BARRIER_LAYOUT` needs `Device10`")]
    BarrierLayoutNeedsDevice10,
}
