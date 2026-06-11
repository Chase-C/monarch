//! Temporary memory allocation for per-frame data.
//! Note: This module is infrastructure for future per-frame allocations.
#![allow(dead_code)]

use std::sync::Arc;

use crate::{
    allocate::{
        AllocationCreateDesc, AllocationScheme, Allocator, MemoryLayout, MemoryLocation, allocation::MappedAllocation,
    },
    types,
    vulkan::{allocate::VulkanAllocator, instance::DeviceContext, metadata::BufferMetadata},
};

use ash::vk;

pub struct TempBuffer {
    pub buffer: types::Handle<types::Buffer>,
    pub data: MappedAllocation,
    pub offset: u32,
}

pub(crate) struct MemoryBlock {
    pub(crate) buffer: types::Handle<types::Buffer>,
    pub(crate) data: MappedAllocation,
    pub(crate) alignment: u32,
}

pub(crate) struct TempAllocator {
    pub(crate) blocks: Vec<MemoryBlock>,
    pub(crate) unused: Vec<MemoryBlock>,
    pub(crate) block_size: u32,
    pub(crate) byte_offset: u32,
    pub(crate) alignment: u32,
    pub(crate) device: Arc<DeviceContext>,
    pub(crate) allocator: Arc<std::sync::RwLock<Allocator<VulkanAllocator>>>,
}

impl TempAllocator {
    pub(crate) fn new(
        block_size: u32,
        device: Arc<DeviceContext>,
        allocator: Arc<std::sync::RwLock<Allocator<VulkanAllocator>>>,
    ) -> Result<Self, types::ResourceError> {
        let mut temp_allocator = Self {
            blocks: Vec::new(),
            unused: Vec::new(),
            block_size,
            byte_offset: 0,
            alignment: 1, // Temporary value, will be set after creating initial block
            device,
            allocator,
        };

        // Create initial memory block and determine alignment
        let initial_block = temp_allocator.create_memory_block()?;

        temp_allocator.alignment = initial_block.alignment;
        temp_allocator.blocks.push(initial_block);

        Ok(temp_allocator)
    }

    /// Creates an empty TempAllocator without initial blocks for use as dummy/replacement
    pub(crate) fn dummy(
        device: Arc<DeviceContext>,
        allocator: Arc<std::sync::RwLock<Allocator<VulkanAllocator>>>,
    ) -> Self {
        Self {
            blocks: Vec::new(),
            unused: Vec::new(),
            block_size: 256,
            byte_offset: 0,
            alignment: 256, // Default alignment, will be determined when first block is created
            device,
            allocator,
        }
    }

    pub(crate) fn allocate(
        &mut self,
        size: u32,
    ) -> Result<TempBuffer, types::ResourceError> {
        if size > self.block_size {
            return Err(types::ResourceError::TempAllocationTooLarge {
                requested: size,
                block_size: self.block_size,
            });
        }

        let align_mask = self.alignment - 1;
        let mut offset = (self.byte_offset + align_mask) & !align_mask;
        let aligned_end = offset + size;

        // Check if we need a new block
        if self.blocks.is_empty() || aligned_end > self.block_size {
            // Try to reuse an unused block first
            if let Some(block) = self.unused.pop() {
                self.blocks.push(block);
            } else {
                // Create a new block
                let new_block = self.create_memory_block()?;
                self.blocks.push(new_block);
            }

            offset = 0;
            self.byte_offset = size;
        } else {
            self.byte_offset = aligned_end;
        }

        let current_block = self
            .blocks
            .last()
            .expect("block list empty after ensuring a block exists");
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

    fn create_memory_block(&self) -> Result<MemoryBlock, types::ResourceError> {
        // Create a new memory block when needed
        // Include SHADER_DEVICE_ADDRESS for consistency with bindless architecture
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(self.block_size as u64)
            .usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { self.device.handles.device.create_buffer(&buffer_create_info, None)? };

        let mut allocator = self.allocator.write().expect("allocator lock poisoned");
        let allocation = allocator.allocate(AllocationCreateDesc {
            name: "Temp Buffer Block",
            location: MemoryLocation::CpuToGpu,
            layout: MemoryLayout::Linear,
            scheme: AllocationScheme::ManagedBuffer(buffer),
        })?;

        unsafe {
            self.device.handles.device.bind_buffer_memory(
                buffer,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        // Get buffer device address for BDA/bindless access
        let device_address = unsafe {
            self.device
                .handles
                .device
                .get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(buffer))
        };

        // Get mapped pointer before moving allocation into metadata
        let mapped_slab = allocation
            .mapped_slab()
            .ok_or(types::ResourceError::BufferNotMappable)?;

        let mem_reqs = unsafe { self.device.handles.device.get_buffer_memory_requirements(buffer) };

        let mut resources = self.device.resources.write().expect("resource registry lock poisoned");
        let key = resources.buffers.insert(Some(BufferMetadata {
            buffer,
            allocation,
            device_address,
            _debug_name: Some("Temp Buffer Block".to_string()),
        }));

        Ok(MemoryBlock {
            buffer: types::Handle::new(key),
            data: mapped_slab,
            alignment: mem_reqs.alignment as u32,
        })
    }
}
