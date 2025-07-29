pub mod offset_allocator;
pub mod dedicated_allocator;

pub use offset_allocator::*;
pub use dedicated_allocator::*;

type Alignment = u32;

#[derive(Debug)]
pub enum SubAllocation {
    Offset(OffsetAllocation),
    Dedicated,
    Invalid,
}

#[derive(Debug)]
pub enum SubAllocator {
    Offset(OffsetAllocator, Alignment),
    Dedicated(DedicatedAllocator),
}

impl SubAllocation {
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Invalid => false,
            _             => true,
        }
    }

    pub fn offset(&self) -> u32 {
        match self {
            Self::Offset(allocation) => allocation.offset(),
            _                        => 0,
        }
    }

    pub fn chunk_id(&self) -> u32 {
        match self {
            Self::Offset(allocation) => allocation.node_index().get(),
            _                        => 0,
        }
    }
}

impl From<Option<OffsetAllocation>> for SubAllocation {
    fn from(allocation: Option<OffsetAllocation>) -> Self {
        match allocation {
            Some(allocation) => SubAllocation::Offset(allocation),
            None             => SubAllocation::Invalid,
        }
    }
}

impl From<Result<OffsetAllocation, AllocError>> for SubAllocation {
    fn from(result: Result<OffsetAllocation, AllocError>) -> Self {
        match result {
            Ok(allocation) => SubAllocation::Offset(allocation),
            Err(_)         => SubAllocation::Invalid,
        }
    }
}

impl From<Option<DedicatedAllocation>> for SubAllocation {
    fn from(allocation: Option<DedicatedAllocation>) -> Self {
        match allocation {
            Some(_) => SubAllocation::Dedicated,
            None    => SubAllocation::Invalid,
        }
    }
}

impl Default for SubAllocation {
    fn default() -> Self {
        Self::Invalid
    }
}

impl SubAllocator {
    pub fn new(
        size:      u32,
        alignment: u32,
        dedicated: bool,
    ) -> Self {
        if dedicated {
            Self::Dedicated(DedicatedAllocator::new(size))
        } else {
            // AIDEV-NOTE: Scale total size to alignment units for OffsetAllocator
            let size_in_units = (size + alignment - 1) / alignment;
            Self::Offset(OffsetAllocator::new(size_in_units, 1024 * 1024).expect("Failed to create offset allocator"), alignment)
        }
    }

    pub fn allocate(
        &mut self,
        size: u32,
    ) -> SubAllocation {
        match self {
            Self::Offset(offset, alignment) => {
                // AIDEV-NOTE: Scale size to alignment units - each unit in OffsetAllocator represents alignment bytes
                let aligned_units = (size + *alignment - 1) / *alignment;
                offset.allocate(aligned_units).into()
            },
            Self::Dedicated(dedicated) => dedicated.allocate(size).into(),
        }
    }

    pub fn free(
        &mut self,
        allocation: SubAllocation,
    ) {
        match (self, allocation) {
            (SubAllocator::Offset(allocator, _), SubAllocation::Offset(allocation)) => allocator.free(allocation),
            (SubAllocator::Dedicated(allocator), SubAllocation::Dedicated)          => allocator.free(),
            _ => { },
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Offset(offset, _)    => offset.is_empty(),
            Self::Dedicated(dedicated) => dedicated.is_empty(),
        }
    }
}
