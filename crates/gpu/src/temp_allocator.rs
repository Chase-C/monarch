use std::error::Error;

use crate::{ allocate::allocation::MappedAllocation, types };

pub struct TempBuffer {
    pub buffer: types::Handle<types::Buffer>,
    pub data:   MappedAllocation,
    pub offset: u32,
}

pub(crate) struct MemoryBlock {
    pub(crate) buffer: types::Handle<types::Buffer>,
    pub(crate) data:   MappedAllocation,
}

pub(crate) struct TempAllocator {
    pub(crate) blocks:      Vec<MemoryBlock>,
    pub(crate) unused:      Vec<MemoryBlock>,
    pub(crate) block_size:  u32,
    pub(crate) byte_offset: u32,
}

impl TempAllocator {
    pub(crate) fn allocate(
        &mut self,
        size:       u32,
        alignment:  u32,
        next_block: impl FnOnce() -> Result<MemoryBlock, Box<dyn Error>>,
    ) -> Result<TempBuffer, Box<dyn Error>> {
        assert!(size <= self.block_size);

        let align_mask = alignment - 1;
        let mut offset = (self.byte_offset + align_mask) & !align_mask;
        self.byte_offset = offset + size;

        if self.byte_offset > self.block_size {
            if self.unused.is_empty() {
                self.blocks.push(next_block()?);
            } else {
                self.blocks.push(self.unused.pop().unwrap());
            }

            offset           = 0;
            self.byte_offset = size;
        }

        let current_block = self.blocks.last().unwrap();
        Ok(TempBuffer {
            buffer: current_block.buffer,
            data:   MappedAllocation {
                ptr: unsafe { current_block.data.ptr.add(offset as _) },
                size: size as _,
            },
            offset,
        })
    }

    pub(crate) fn reset(&mut self) {
        self.byte_offset = 0;
        self.unused.extend(self.blocks.drain(1..));
    }
}
