use log::error;

use super::{
    allocation::Allocation,
    memory_block::{ MemoryBlock, MemoryBlockCreateDesc },
    types::{ AllocationCreateDesc, DeviceAllocator, AllocationError },
};

#[derive(Debug)]
pub(crate) struct BlockHeap<D: DeviceAllocator> {
    pub(crate) memory_blocks: Vec<Option<MemoryBlock<D>>>,
    pub(crate) memory_type:   D::MemoryType,
    pub(crate) alignment:     u32,
    pub(crate) block_size:    u32,
    pub(crate) max_size:      u32,
    pub(crate) mappable:      bool,
}

impl<D: DeviceAllocator> BlockHeap<D> {
    pub(crate) fn allocate(
        &mut self,
        create_desc: AllocationCreateDesc<'_, D::Buffer, D::Texture>,
        device:      &D,
        size:        u32,
    ) -> Result<Allocation<D::Memory>, AllocationError> {
        if self.max_size > 0 && size > self.max_size {
            error!("Allocation size {} is greater than max size {}.", size, self.max_size);
            return Err(AllocationError::OutOfMemory);
        }

        let is_dedicated   = create_desc.scheme.is_dedicated();
        let personal_block = size > self.block_size;
        let heap_type      = (create_desc.location, self.alignment);

        if !is_dedicated || !personal_block {
            // Try to allocate from an existing block
            for (mem_block_i, mem_block) in self.memory_blocks.iter_mut().enumerate().filter_map(|(i, x)| x.as_mut().map(|x| (i, x))) {
                let allocation = mem_block.sub_allocator.allocate(size);
                if allocation.is_valid() {
                    return Ok(Allocation {
                        sub_allocation:     allocation,
                        size,
                        memory_block_index: mem_block_i as u32,
                        device_memory:      mem_block.device_memory,
                        heap_type,
                        is_dedicated:       false,
                        name:               Some(create_desc.name.into()),
                    });
                }
            }
        }

        let block_size = if is_dedicated || personal_block { size } else { self.block_size };
        let mut mem_block = MemoryBlock::new(
            MemoryBlockCreateDesc {
                device,
                size:        block_size,
                memory_type: self.memory_type,
                alignment:   self.alignment,
                mapped:      self.mappable,
                scheme:      create_desc.scheme,
            },
        )?;

        let sub_allocation = mem_block.sub_allocator.allocate(size);
        if !sub_allocation.is_valid() {
            error!("Failed to allocate {} bytes from memory block.", size);
            return Err(AllocationError::OutOfMemory);
        }

        let mut block_index = None;
        for (i, block) in self.memory_blocks.iter().enumerate() {
            if block.is_none() {
                block_index = Some(i);
                break;
            }
        }

        let device_memory = mem_block.device_memory;
        match block_index {
            Some(i) => { self.memory_blocks[i].replace(mem_block); },
            None    => { self.memory_blocks.push(Some(mem_block)); },
        };

        let block_index = block_index
            .unwrap_or(self.memory_blocks.len() - 1);

        Ok(Allocation {
            sub_allocation,
            size,
            memory_block_index: block_index as u32,
            device_memory,
            heap_type,
            is_dedicated: false,
            name:         Some(create_desc.name.into()),
        })
    }

    pub(crate) fn free(
        &mut self,
        allocation: Allocation<D::Memory>,
        device:     &D,
    ) -> Result<(), AllocationError> {
        let block_idx = allocation.memory_block_index;
        let mem_block = self.memory_blocks[block_idx as usize]
            .as_mut()
            .ok_or_else(|| AllocationError::Internal("Memory block must be Some.".into()))?;

        mem_block.sub_allocator.free(allocation.sub_allocation);

        if mem_block.sub_allocator.is_empty() {
            let block = self.memory_blocks[block_idx as usize].take();
            let block = block.ok_or_else(|| {
                AllocationError::Internal("Memory block must be Some.".into())
            })?;
            block.destroy(device);
        }

        Ok(())
    }
}
