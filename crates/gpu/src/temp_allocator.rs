use std::error::Error;

use crate::{allocate::allocation::MappedAllocation, types};

pub struct TempBuffer {
    pub buffer: types::Handle<types::Buffer>,
    pub data: MappedAllocation,
    pub offset: u32,
}

pub(crate) struct MemoryBlock {
    pub(crate) buffer: types::Handle<types::Buffer>,
    pub(crate) data: MappedAllocation,
}

pub(crate) struct TempAllocator {
    pub(crate) blocks: Vec<MemoryBlock>,
    pub(crate) unused: Vec<MemoryBlock>,
    pub(crate) block_size: u32,
    pub(crate) byte_offset: u32,
}

impl TempAllocator {
    pub(crate) fn new(block_size: u32) -> Self {
        Self {
            blocks: Vec::new(),
            unused: Vec::new(),
            block_size,
            byte_offset: 0,
        }
    }

    pub(crate) fn allocate(
        &mut self,
        size: u32,
        alignment: u32,
        next_block: impl FnOnce() -> Result<MemoryBlock, Box<dyn Error>>,
    ) -> Result<TempBuffer, Box<dyn Error>> {
        if size > self.block_size {
            return Err(format!("Requested size {} exceeds block size {}", size, self.block_size).into());
        }

        let align_mask = alignment - 1;
        let mut offset = (self.byte_offset + align_mask) & !align_mask;
        let aligned_end = offset + size;

        // Check if we need a new block
        if self.blocks.is_empty() || aligned_end > self.block_size {
            // Try to reuse an unused block first
            if let Some(block) = self.unused.pop() {
                self.blocks.push(block);
            } else {
                // Create a new block
                self.blocks.push(next_block()?);
            }

            offset = 0;
            self.byte_offset = size;
        } else {
            self.byte_offset = aligned_end;
        }

        let current_block = self.blocks.last().ok_or("No available memory block")?;
        Ok(TempBuffer {
            buffer: current_block.buffer,
            data: MappedAllocation {
                ptr: unsafe { current_block.data.ptr.add(offset as _) },
                size: size as _,
            },
            offset,
        })
    }

    pub(crate) fn reset(&mut self) {
        self.byte_offset = 0;
        // Move all blocks except potentially the first to unused
        if self.blocks.len() > 1 {
            self.unused.extend(self.blocks.drain(1..));
        }
    }
}
