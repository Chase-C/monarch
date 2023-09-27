use ash::{ Device, vk };
use slotmap::{ SlotMap, DefaultKey };
use std::error::Error;
use std::sync::Arc;
use std::thread::ThreadId;

use crate::device::MonarchDevice;

use super::super::allocate::allocator::Allocator;
use super::allocate::VulkanAllocator;
use super::renderer::VulkanRenderer;
use super::resource_manager::ResourceManager;
use super::types::{
    VkBuffer,
    VkImage,
};

pub struct QueueLayout {
    graphics_queue: vk::Queue,
    compute_queue:  vk::Queue,
    transfer_queue: vk::Queue,

    graphics_family_index: u32,
    compute_family_index:  u32,
    transfer_family_index: u32,
}

pub struct VulkanDevice {
    pub renderer: Arc<VulkanRenderer>,

    pub device:            Device,
    pub physical_device:   vk::PhysicalDevice,
    pub memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub allocator:         Allocator<VulkanAllocator>,
    pub queue_layout:      QueueLayout,
    pub objects:           DeviceObjects,
}

#[derive(Default)]
pub struct DeviceObjects {
    pub buffers: SlotMap<DefaultKey, VkBuffer>,
    pub images:  SlotMap<DefaultKey, VkImage>,
}

impl MonarchDevice for VulkanDevice {
}

impl VulkanDevice {
    pub fn get_resource_manager(
        &self,
        thread_id: &ThreadId,
    ) -> ResourceManager {
        todo!()
    }

    pub fn create_resource_manager(
        &self,
    ) -> Result<ResourceManager, Box<dyn Error>> {
        let pool_create_info = vk::CommandPoolCreateInfo::builder()
            .flags(vk::CommandPoolCreateFlags::TRANSIENT)
            .queue_family_index(self.queue_family_index);

        let command_pool = unsafe {
            self.device.create_command_pool(&pool_create_info, None).unwrap()
        };

        let command_buffer_allocate_info = vk::CommandBufferAllocateInfo::builder()
            .command_buffer_count(1)
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY);

        let command_buffers = unsafe {
            self.device.allocate_command_buffers(&command_buffer_allocate_info).unwrap()
        };

        let semaphore_create_info = vk::SemaphoreCreateInfo::default();

        let present_complete_semaphore = unsafe {
            self.device
                .create_semaphore(&semaphore_create_info, None)
                .unwrap()
        };

        let rendering_complete_semaphore = unsafe {
            self.device
                .create_semaphore(&semaphore_create_info, None)
                .unwrap()
        };

        let fence_create_info = vk::FenceCreateInfo::builder()
            .flags(vk::FenceCreateFlags::SIGNALED);

        let command_fence = unsafe {
            self.device
                .create_fence(&fence_create_info, None)
                .expect("Create fence failed.")
        };

        Ok(ResourceManager {
            device_stuff: self,
            command_pool,
            command_buffers,
            present_complete_semaphore,
            rendering_complete_semaphore,
            command_fence,
        })
    }
}

impl Drop for VulkanDevice {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_device(None);
        }
    }
}
