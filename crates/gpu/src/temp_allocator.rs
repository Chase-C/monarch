use std::error::Error;
use std::sync::Arc;

use crate::{
    allocate::{allocation::MappedAllocation, AllocationCreateDesc, AllocationScheme, MemoryLocation, MemoryLayout, Allocator},
    types,
    vulkan::{
        allocate::VulkanAllocator,
        renderer::DeviceShared,
        metadata::BufferMetadata,
    },
};
use ash::{vk, vk::Handle};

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
    pub(crate) alignment: u32,
    pub(crate) device: Arc<DeviceShared>,
    pub(crate) allocator: Arc<std::sync::RwLock<Allocator<VulkanAllocator>>>,
}

impl TempAllocator {
    pub(crate) fn new(
        block_size: u32,
        device: Arc<DeviceShared>,
        allocator: Arc<std::sync::RwLock<Allocator<VulkanAllocator>>>,
    ) -> Result<Self, Box<dyn Error>> {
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
        
        // Determine alignment from buffer memory requirements
        let mem_reqs = unsafe { 
            temp_allocator.device.device.get_buffer_memory_requirements(
                ash::vk::Buffer::from_raw(initial_block.buffer.data())
            )
        };
        temp_allocator.alignment = mem_reqs.alignment as u32;
        
        temp_allocator.blocks.push(initial_block);
        
        Ok(temp_allocator)
    }
    
    /// Creates an empty TempAllocator without initial blocks for use as dummy/replacement
    pub(crate) fn empty(
        block_size: u32,
        device: Arc<DeviceShared>,
        allocator: Arc<std::sync::RwLock<Allocator<VulkanAllocator>>>,
    ) -> Self {
        Self {
            blocks: Vec::new(),
            unused: Vec::new(),
            block_size,
            byte_offset: 0,
            alignment: 256, // Default alignment, will be determined when first block is created
            device,
            allocator,
        }
    }
    
    fn create_memory_block(&self) -> Result<MemoryBlock, Box<dyn Error>> {
        // Create a new memory block when needed
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(self.block_size as u64)
            .usage(vk::BufferUsageFlags::TRANSFER_SRC)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { 
            self.device.device.create_buffer(&buffer_create_info, None)? 
        };

        let mut allocator = self.allocator.write().unwrap();
        let allocation = allocator.allocate(AllocationCreateDesc {
            name: "Temp Buffer Block",
            location: MemoryLocation::CpuToGpu,
            layout: MemoryLayout::Linear,
            scheme: AllocationScheme::ManagedBuffer(buffer),
        })?;

        unsafe {
            self.device.device.bind_buffer_memory(
                buffer,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        // Store buffer metadata
        let handle = types::Handle::new(buffer.as_raw());
        self.device.resources.buffers.insert(
            handle.data(),
            BufferMetadata {
                allocation: Some(allocation),
                size: self.block_size as u64,
                debug_name: Some("Temp Buffer Block".to_string()),
            }
        );

        // Get mapped pointer for the buffer
        let buffer_metadata = self.device.resources.buffers
            .get(&handle.data())
            .ok_or("Unable to find temp buffer after creation")?;
        
        let mapped_slab = buffer_metadata.allocation.as_ref()
            .and_then(|alloc| alloc.mapped_slab())
            .ok_or("Temp buffer is not mappable")?;

        Ok(MemoryBlock {
            buffer: handle,
            data: mapped_slab,
        })
    }

    pub(crate) fn allocate(
        &mut self,
        size: u32,
    ) -> Result<TempBuffer, Box<dyn Error>> {
        if size > self.block_size {
            return Err(format!("Requested size {} exceeds block size {}", size, self.block_size).into());
        }

        let align_mask = self.alignment - 1;
        let mut offset = (self.byte_offset + align_mask) & !align_mask;
        let mut aligned_end = offset + size;

        // Check if we need a new block
        if self.blocks.is_empty() || aligned_end > self.block_size {
            // Try to reuse an unused block first
            if let Some(block) = self.unused.pop() {
                self.blocks.push(block);
            } else {
                // Create a new block
                let new_block = self.create_memory_block()?;
                
                // If this is the first block and alignment hasn't been determined yet, determine it now
                if self.alignment == 256 && self.blocks.is_empty() {
                    let mem_reqs = unsafe { 
                        self.device.device.get_buffer_memory_requirements(
                            ash::vk::Buffer::from_raw(new_block.buffer.data())
                        )
                    };
                    self.alignment = mem_reqs.alignment as u32;
                    // Recalculate alignment with the correct value
                    let align_mask = self.alignment - 1;
                    offset = (self.byte_offset + align_mask) & !align_mask;
                    aligned_end = offset + size;
                }
                
                self.blocks.push(new_block);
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
