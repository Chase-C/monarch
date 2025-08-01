use thiserror::Error;

pub type DedicatedAllocation = u32;

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum DedicatedAllocatorError {
    #[error("Dedicated allocator already has an active allocation")]
    AlreadyAllocated,
    #[error("Requested size {requested} does not match allocator size {expected}")]
    SizeMismatch { requested: u32, expected: u32 },
}

#[derive(Debug)]
pub struct DedicatedAllocator {
    size: u32,
    allocated: u32,
}

impl DedicatedAllocator {
    pub fn new(size: u32) -> Self {
        Self { size, allocated: 0 }
    }

    pub fn allocate(
        &mut self,
        size: u32,
    ) -> Result<DedicatedAllocation, DedicatedAllocatorError> {
        if self.allocated != 0 {
            return Err(DedicatedAllocatorError::AlreadyAllocated);
        }

        if self.size != size {
            return Err(DedicatedAllocatorError::SizeMismatch {
                requested: size,
                expected: self.size,
            });
        }

        self.allocated = size;
        Ok(size)
    }

    pub fn free(&mut self) {
        self.allocated = 0;
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.allocated == 0
    }
}
