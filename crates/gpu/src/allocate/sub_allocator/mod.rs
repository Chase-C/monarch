pub mod dedicated_allocator;
pub mod offset_allocator;

pub use dedicated_allocator::*;
use log::debug;
pub use offset_allocator::*;
use thiserror::Error;

type Alignment = u32;

#[derive(Error, Debug)]
pub enum SubAllocatorError {
    #[error("Offset allocator error: {0}")]
    Offset(#[from] OffsetAllocError),
    #[error("Dedicated allocator error: {0}")]
    Dedicated(#[from] DedicatedAllocatorError),
}

#[derive(Debug)]
pub enum SubAllocation {
    Offset(OffsetAllocation),
    Dedicated,
}

#[derive(Debug)]
pub enum SubAllocator {
    Offset(OffsetAllocator, Alignment),
    Dedicated(DedicatedAllocator),
}

impl SubAllocation {

    pub fn offset(&self) -> u32 {
        match self {
            Self::Offset(allocation) => allocation.offset(),
            _ => 0,
        }
    }

    pub fn chunk_id(&self) -> u32 {
        match self {
            Self::Offset(allocation) => allocation.node_index().get(),
            _ => 0,
        }
    }
}



impl SubAllocator {
    pub fn new(
        size: u32,
        alignment: u32,
        dedicated: bool,
    ) -> Self {
        if dedicated {
            Self::Dedicated(DedicatedAllocator::new(size))
        } else {
            // AIDEV-NOTE: Scale total size to alignment units for OffsetAllocator
            let size_in_units = (size + alignment - 1) / alignment;
            Self::Offset(
                OffsetAllocator::new(size_in_units, 8 * 1024).expect("Failed to create offset allocator"),
                alignment,
            )
        }
    }

    pub fn allocate(
        &mut self,
        size: u32,
    ) -> Result<SubAllocation, SubAllocatorError> {
        match self {
            Self::Offset(offset, alignment) => {
                // AIDEV-NOTE: Scale size to alignment units - each unit in OffsetAllocator represents alignment bytes
                let aligned_units = (size + *alignment - 1) / *alignment;
                let allocation = offset.allocate(aligned_units)?;
                Ok(SubAllocation::Offset(allocation))
            },
            Self::Dedicated(dedicated) => {
                dedicated.allocate(size)?;
                Ok(SubAllocation::Dedicated)
            },
        }
    }

    pub fn free(
        &mut self,
        allocation: SubAllocation,
    ) {
        match (self, allocation) {
            (SubAllocator::Offset(allocator, _), SubAllocation::Offset(allocation)) => allocator.free(allocation),
            (SubAllocator::Dedicated(allocator), SubAllocation::Dedicated) => allocator.free(),
            _ => {},
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Offset(offset, _) => offset.is_empty(),
            Self::Dedicated(dedicated) => dedicated.is_empty(),
        }
    }
}
