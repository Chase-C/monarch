use super::{
    sub_allocator::SubAllocation,
    types::{DeviceMemory, HeapType, SendSyncPtr},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allocation<Memory: DeviceMemory> {
    pub(crate) sub_allocation: SubAllocation,
    pub(crate) size: u32,
    pub(crate) memory_block_index: u32,
    pub(crate) device_memory: Memory,
    pub(crate) heap_type: HeapType,
    pub(crate) is_dedicated: bool,
    pub(crate) _name: Option<String>,
}

#[derive(Debug)]
pub struct MappedAllocation {
    pub ptr: *mut u8,
    pub size: usize,
}

// SAFETY: `ptr` is a mapped range owned by the allocation that created this
// slab. Moving the slab between threads does not invalidate the mapping, and
// concurrent access is controlled by the owning resource/descriptor locks.
unsafe impl Send for MappedAllocation {}

// SAFETY: Shared references expose only the pointer value and size. Mutable
// writes require `&mut self` through `presser::Slab` and are synchronized by
// the structures that own mapped allocations.
unsafe impl Sync for MappedAllocation {}

impl<Memory: DeviceMemory> Allocation<Memory> {
    pub fn mapped_slab(&self) -> Option<MappedAllocation> {
        if self.size > isize::MAX as _ {
            return None;
        }

        // sub-allocation within the larger memory block, not return the base pointer
        let base_ptr: *mut u8 = self.mapped_ptr()?.cast().as_ptr();
        let offset_ptr = unsafe { base_ptr.add(self.offset() as usize) };

        Some(MappedAllocation {
            ptr: offset_ptr,
            size: self.size as usize,
        })
    }

    /// Returns the underlying device memory handle.
    ///
    /// # Safety
    ///
    /// The caller must ensure the returned memory handle is not used after the
    /// allocation is freed. Using a freed memory handle results in undefined behavior.
    pub unsafe fn memory(&self) -> Memory {
        self.device_memory
    }

    pub fn is_dedicated(&self) -> bool {
        self.is_dedicated
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn offset(&self) -> u32 {
        match &self.sub_allocation {
            SubAllocation::Offset(_) => {
                // Scale offset from alignment units back to bytes for offset allocator
                let (_, alignment, _) = self.heap_type;
                self.sub_allocation.offset() * alignment
            },
            _ => self.sub_allocation.offset(),
        }
    }

    fn mapped_ptr(&self) -> Option<std::ptr::NonNull<std::ffi::c_void>> {
        self.device_memory.mapped_ptr().map(|SendSyncPtr(p)| p)
    }
}

unsafe impl presser::Slab for MappedAllocation {
    fn base_ptr(&self) -> *const u8 {
        self.ptr
    }

    fn base_ptr_mut(&mut self) -> *mut u8 {
        self.ptr
    }

    fn size(&self) -> usize {
        self.size
    }
}
