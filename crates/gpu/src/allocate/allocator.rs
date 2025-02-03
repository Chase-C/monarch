use std::collections::HashMap;

use log::debug;

use super::{
    allocation::Allocation,
    block_heap::BlockHeap,
    types::{
        DeviceAllocator, AllocationSizes, AllocationError, AllocationCreateDesc, HeapType, MemoryLocation, DeviceMemoryRequirements,
    },
};

pub struct AllocatorCreateDesc<D: DeviceAllocator> {
    pub device:                D,
    pub buffer_device_address: bool,
    pub allocation_sizes:      AllocationSizes,
}

pub struct Allocator<D: DeviceAllocator> {
    device:           D,
    block_heaps:      HashMap<HeapType, BlockHeap<D>>,
    allocation_sizes: AllocationSizes,
}

impl<D: DeviceAllocator> Allocator<D> {
    pub fn new(
        create_desc: AllocatorCreateDesc<D>,
    ) -> Self {
        Self {
            device:           create_desc.device,
            block_heaps:      HashMap::default(),
            allocation_sizes: create_desc.allocation_sizes,
        }
    }

    pub fn allocate(
        &mut self,
        create_desc: AllocationCreateDesc<'_, D::Buffer, D::Texture>,
    ) -> Result<Allocation<D::Memory>, AllocationError> {
        let requirements = self.device.memory_requirements(&create_desc.scheme);
        let memory_type  = self.device
            .memory_type_for_usage(requirements, create_desc.location)
            .ok_or(AllocationError::NoCompatibleMemoryTypeFound)?;

        let block_heap = self.block_heaps
            .entry((create_desc.location, requirements.alignment()))
            .or_insert(BlockHeap {
                memory_blocks: Vec::new(),
                memory_type,
                alignment:  requirements.alignment(),
                block_size: self.allocation_sizes.memblock_size_for_location(create_desc.location),
                max_size:   0,
                mappable:   create_desc.location != MemoryLocation::GpuOnly,
            });

        block_heap.allocate(create_desc, &self.device, requirements.size())
    }

    pub fn free(
        &mut self,
        allocation: Allocation<D::Memory>,
    ) -> Result<(), AllocationError> {
        if allocation.is_null() {
            return Ok(());
        }

        let block_heap = self.block_heaps.get_mut(&allocation.heap_type);
        match block_heap {
            Some(block_heap) => block_heap.free(allocation, &self.device),
            None             => Err(AllocationError::InvalidAllocation),
        }
    }
}

impl<D: DeviceAllocator> Drop for Allocator<D> {
    fn drop(&mut self) {
        debug!("Dropping Vulkan device allocator");
        // Free all remaining memory blocks
        for block_heap in self.block_heaps.values_mut() {
            for mem_block in block_heap.memory_blocks.iter_mut() {
                let block = mem_block.take();
                if let Some(block) = block {
                    block.destroy(&self.device);
                }
            }
        }
    }
}
