use std::marker::PhantomData;
use super::{
    sub_allocator::SubAllocation,
    types::{ DeviceAllocator, DeviceMemory, HeapType, SendSyncPtr },
};

#[derive(Debug)]
pub struct Allocation<D: DeviceAllocator> {
    pub(crate) sub_allocation:     SubAllocation,
    pub(crate) size:               u32,
    pub(crate) memory_block_index: u32,
    pub(crate) device_memory:      D::Memory,
    pub(crate) heap_type:          HeapType,
    pub(crate) is_dedicated:       bool,
    pub(crate) name:               Option<Box<str>>,
}

impl<D: DeviceAllocator> Allocation<D> {
    pub fn try_as_mapped_slab<'a>(
        &'a mut self,
    ) -> Option<MappedAllocationSlab<'a, D>> {
        let mapped_ptr = self.mapped_ptr()?.cast().as_ptr();

        if self.size > isize::MAX as _ {
            return None;
        }

        let size = self.size as usize;

        Some(MappedAllocationSlab {
            _borrowed_alloc: PhantomData,
            mapped_ptr,
            size,
        })
    }

    pub unsafe fn memory(&self) -> D::Memory {
        self.device_memory
    }

    pub fn is_dedicated(&self) -> bool {
        self.is_dedicated
    }

    pub fn chunk_id(&self) -> u64 {
        //self.sub_allocation.metadata.into()
        0
    }

    pub fn offset(&self) -> u64 {
        //self.sub_allocation.offset.into()
        0
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn mapped_ptr(&self) -> Option<std::ptr::NonNull<std::ffi::c_void>> {
        self.device_memory.mapped_ptr().map(|SendSyncPtr(p)| p)
    }

    fn mapped_slice(&self) -> Option<&[u8]> {
        self.mapped_ptr().map(|ptr| unsafe {
            std::slice::from_raw_parts(ptr.cast().as_ptr(), self.size as usize)
        })
    }

    fn mapped_slice_mut(&mut self) -> Option<&mut [u8]> {
        self.mapped_ptr().map(|ptr| unsafe {
            std::slice::from_raw_parts_mut(ptr.cast().as_ptr(), self.size as usize)
        })
    }

    pub fn is_null(&self) -> bool {
        !self.sub_allocation.is_valid()
    }
}

/*
impl<D: AllocationDevice> Default for Allocation<D> {
    fn default() -> Self {
        Self {
            sub_allocation:     SubAllocation::default(),
            size:               0,
            memory_block_index: !0,
            device_memory:      <D::Memory as Default>::default(),
            heap_type:          
            name:               None,
            is_dedicated:       false,
        }
    }
}
*/

pub struct MappedAllocationSlab<'a, D: DeviceAllocator> {
    _borrowed_alloc: PhantomData<&'a mut Allocation<D>>,
    mapped_ptr: *mut u8,
    size: usize,
}

unsafe impl<'a, D: DeviceAllocator> presser::Slab for MappedAllocationSlab<'a, D> {
    fn base_ptr(&self) -> *const u8 {
        self.mapped_ptr
    }

    fn base_ptr_mut(&mut self) -> *mut u8 {
        self.mapped_ptr
    }

    fn size(&self) -> usize {
        self.size
    }
}

unsafe impl<D: DeviceAllocator> presser::Slab for Allocation<D> {
    fn base_ptr(&self) -> *const u8 {
        self.device_memory
            .mapped_ptr()
            .expect("tried to use a non-mapped Allocation as a Slab")
            .0
            .as_ptr()
            .cast()
    }

    fn base_ptr_mut(&mut self) -> *mut u8 {
        self.device_memory
            .mapped_ptr()
            .expect("tried to use a non-mapped Allocation as a Slab")
            .0
            .as_ptr()
            .cast()
    }

    fn size(&self) -> usize {
        if self.size > isize::MAX as _ {
            panic!("tried to use an Allocation with size > isize::MAX as a Slab")
        }
        // this will always work if the above passed
        self.size as usize
    }
}
