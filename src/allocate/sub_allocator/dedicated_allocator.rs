pub type DedicatedAllocation = u32;

#[derive(Debug)]
pub struct DedicatedAllocator {
    size:      u32,
    allocated: u32,
}

impl DedicatedAllocator {
    pub fn new(size: u32) -> Self {
        Self {
            size,
            allocated: 0,
        }
    }

    pub fn allocate(&mut self, size: u32) -> Option<DedicatedAllocation> {
        if self.allocated != 0 || self.size != size {
            return None;
        }

        self.allocated = size;
        Some(size)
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
