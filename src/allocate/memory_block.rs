use std::sync::Arc;

use super::{
    sub_allocator::SubAllocator,
    types::{
        DeviceAllocator, AllocationError, AllocationScheme
    },
};

#[derive(Debug)]
pub(crate) struct MemoryBlock<D: DeviceAllocator> {
    pub(crate) size:          u32,
    pub(crate) device_memory: D::Memory,
    pub(crate) sub_allocator: SubAllocator,
}

#[derive(Debug)]
pub(crate) struct MemoryBlockCreateDesc<D: DeviceAllocator> {
    pub(crate) device:      Arc<D>,
    pub(crate) size:        u32,
    pub(crate) memory_type: D::MemoryType,
    pub(crate) alignment:   u32,
    pub(crate) mapped:      bool,
    pub(crate) scheme:      AllocationScheme,
}

impl<D: DeviceAllocator> MemoryBlock<D> {
    pub(crate) fn new(
        create_desc: MemoryBlockCreateDesc<D>,
    ) -> Result<Self, AllocationError> {
        let device_memory = create_desc.device.allocate(
            create_desc.size,
            create_desc.memory_type,
            create_desc.scheme,
            create_desc.mapped,
        )?;

        let sub_allocator = SubAllocator::new(
            create_desc.size,
            create_desc.alignment,
            create_desc.scheme.is_dedicated(),
        );

        Ok(Self {
            size: create_desc.size,
            device_memory,
            sub_allocator,
        })
    }

    pub(crate) fn destroy(
        self,
        device: &D,
    ) {
        device.free(self.device_memory);
    }
}
