use ash::vk::{self, TaggedStructure as _};
use std::sync::Arc;

use crate::allocate::{
    AllocationError, AllocationScheme, DeviceAllocator, DeviceMemory, DeviceMemoryRequirements, MemoryLocation,
    SendSyncPtr,
};

use super::instance::{DeviceHandles, InstanceShared};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VulkanMemory {
    pub(crate) device_memory: vk::DeviceMemory,
    pub(crate) mapped_ptr: Option<SendSyncPtr>,
}

impl DeviceMemory for VulkanMemory {
    fn mapped_ptr(&self) -> Option<SendSyncPtr> {
        self.mapped_ptr
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct VulkanMemoryRequirements(vk::MemoryRequirements);

impl DeviceMemoryRequirements for VulkanMemoryRequirements {
    fn size(&self) -> u32 {
        self.0.size as _
    }
    fn alignment(&self) -> u32 {
        self.0.alignment as _
    }
}

pub(crate) struct VulkanAllocator {
    device: ash::Device,
    memory_types: Vec<vk::MemoryType>,
}

impl VulkanAllocator {
    /// Create a new VulkanAllocator from DeviceHandles and InstanceShared
    pub(crate) fn new_from_handles(
        handles: &DeviceHandles,
        instance: &Arc<InstanceShared>,
    ) -> Self {
        let mem_props = unsafe {
            instance
                .instance
                .get_physical_device_memory_properties(handles.physical_device)
        };

        let memory_types = mem_props.memory_types[..mem_props.memory_type_count as _].into();
        Self {
            device: handles.device.clone(),
            memory_types,
        }
    }

    fn find_memorytype_index(
        &self,
        requirements: &vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Option<u32> {
        self.memory_types
            .iter()
            .enumerate()
            .find(|(idx, memory_type)| {
                (1 << idx) & requirements.memory_type_bits != 0 && memory_type.property_flags.contains(flags)
            })
            .map(|(idx, _)| idx as _)
    }
}

impl DeviceAllocator for VulkanAllocator {
    type Memory = VulkanMemory;
    type MemoryRequirements = VulkanMemoryRequirements;
    type MemoryType = u32;

    type Buffer = vk::Buffer;
    type Texture = vk::Image;

    fn memory_requirements(
        &self,
        scheme: &AllocationScheme<Self::Buffer, Self::Texture>,
    ) -> Self::MemoryRequirements {
        match scheme {
            AllocationScheme::DedicatedBuffer(buffer) | AllocationScheme::ManagedBuffer(buffer) => {
                let requirements = unsafe { self.device.get_buffer_memory_requirements(*buffer) };
                VulkanMemoryRequirements(requirements)
            },
            AllocationScheme::DedicatedImage(image) | AllocationScheme::ManagedImage(image) => {
                let requirements = unsafe { self.device.get_image_memory_requirements(*image) };
                VulkanMemoryRequirements(requirements)
            },
        }
    }

    fn memory_type_for_usage(
        &self,
        requirements: Self::MemoryRequirements,
        location: MemoryLocation,
    ) -> Option<Self::MemoryType> {
        let flags = match location {
            MemoryLocation::GpuOnly => vk::MemoryPropertyFlags::DEVICE_LOCAL,
            MemoryLocation::CpuToGpu => {
                vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::HOST_COHERENT
                    | vk::MemoryPropertyFlags::DEVICE_LOCAL
            },
            MemoryLocation::GpuToCpu => {
                vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::HOST_COHERENT
                    | vk::MemoryPropertyFlags::HOST_CACHED
            },
        };

        let mut memtype = self.find_memorytype_index(&requirements.0, flags);
        if memtype.is_none() {
            let flags = match location {
                MemoryLocation::GpuOnly => vk::MemoryPropertyFlags::DEVICE_LOCAL,
                MemoryLocation::CpuToGpu | MemoryLocation::GpuToCpu => {
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
                },
            };

            memtype = self.find_memorytype_index(&requirements.0, flags);
        }

        memtype
    }

    fn allocate(
        &self,
        size: u32,
        memory_type: Self::MemoryType,
        scheme: &AllocationScheme<Self::Buffer, Self::Texture>,
        mapped: bool,
    ) -> Result<Self::Memory, AllocationError> {
        let (_dedicated_allocation, device_memory) = {
            let allocation_flags = vk::MemoryAllocateFlags::DEVICE_ADDRESS;
            let mut flags_info = vk::MemoryAllocateFlagsInfo::default().flags(allocation_flags);
            let alloc_info = vk::MemoryAllocateInfo::default()
                .allocation_size(size.into())
                .memory_type_index(memory_type)
                .push(&mut flags_info);

            // Flag the memory as dedicated if required.
            let mut dedicated_memory_info = vk::MemoryDedicatedAllocateInfo::default();
            let (dedicated_allocation, alloc_info) = match scheme {
                AllocationScheme::DedicatedBuffer(buffer) => {
                    dedicated_memory_info = dedicated_memory_info.buffer(*buffer);
                    (true, alloc_info.push(&mut dedicated_memory_info))
                },
                AllocationScheme::DedicatedImage(image) => {
                    dedicated_memory_info = dedicated_memory_info.image(*image);
                    (true, alloc_info.push(&mut dedicated_memory_info))
                },
                _ => (false, alloc_info),
            };

            let device_memory = unsafe { self.device.allocate_memory(&alloc_info, None) }.map_err(|e| match e {
                vk::Result::ERROR_OUT_OF_DEVICE_MEMORY => AllocationError::OutOfMemory,
                e => AllocationError::Internal(format!("Unexpected error in vkAllocateMemory: {:?}", e)),
            })?;

            (dedicated_allocation, device_memory)
        };

        let mapped_ptr = mapped
            .then(|| unsafe {
                self.device
                    .map_memory(device_memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
                    .map_err(|e| {
                        self.device.free_memory(device_memory, None);
                        AllocationError::FailedToMap(e.to_string())
                    })
                    .and_then(|p| {
                        std::ptr::NonNull::new(p)
                            .map(SendSyncPtr)
                            .ok_or_else(|| AllocationError::FailedToMap("Returned mapped pointer is null".to_owned()))
                    })
            })
            .transpose()?;

        Ok(Self::Memory {
            device_memory,
            mapped_ptr,
        })
    }

    fn free(
        &self,
        memory: Self::Memory,
    ) {
        if memory.mapped_ptr.is_some() {
            unsafe { self.device.unmap_memory(memory.device_memory) };
        }

        unsafe { self.device.free_memory(memory.device_memory, None) };
    }
}
