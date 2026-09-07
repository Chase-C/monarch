//! Descriptor buffer management for bindless resources.
//!
//! This module implements VK_EXT_descriptor_buffer-based bindless resources,
//! where descriptors are stored in GPU buffers that can be indexed directly
//! in shaders using the resource's generational handle index.
//!
//! Descriptor set layout:
//! - Set 0: Samplers (binding 0, PARTIALLY_BOUND)
//! - Set 1: Sampled images (binding 0, PARTIALLY_BOUND)
//! - Set 2: Storage images (binding 0, PARTIALLY_BOUND)
//! - Set 3 (optional): Acceleration structures (binding 0, PARTIALLY_BOUND)

use ash::vk::{self, TaggedStructure as _};
use presser::Slab;
use std::sync::{Arc, RwLock};

use crate::{
    allocate::{
        self,
        allocation::{Allocation, MappedAllocation},
    },
    types::ResourceError,
    vulkan::allocate::{VulkanAllocator, VulkanMemory},
};

use super::instance::DeviceHandles;

pub(crate) struct BindlessDescriptors {
    device: ash::Device,
    allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
    pub(crate) properties: DescriptorBufferProperties,
    /// Set 0: Samplers (binding 0)
    pub(crate) samplers: DescriptorSetBuffer,
    pub(crate) sampler_offset: u64,
    /// Set 1: Sampled images (binding 0)
    pub(crate) sampled_images: DescriptorSetBuffer,
    pub(crate) sampled_image_offset: u64,
    /// Set 2: Storage images (binding 0)
    pub(crate) storage_images: DescriptorSetBuffer,
    pub(crate) storage_image_offset: u64,
    /// Set 3: Acceleration structures (binding 0) - optional
    pub(crate) acceleration_structures: Option<DescriptorSetBuffer>,
    pub(crate) accel_struct_offset: u64,
    /// Flag to track if resources have already been cleaned up
    pub(crate) cleaned_up: bool,
}

/// Descriptor buffer properties cached from the physical device
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct DescriptorBufferProperties {
    pub(crate) max_samplers: u32,
    pub(crate) num_images: u32,
    pub(crate) num_acceleration_structures: u32,
    pub(crate) sampler_size: usize,
    pub(crate) sampled_image_size: usize,
    pub(crate) storage_image_size: usize,
    pub(crate) acceleration_structure_size: usize,
    pub(crate) offset_alignment: u64,
    pub(crate) samplers: vk::DescriptorSetLayout,
    pub(crate) sampled_images: vk::DescriptorSetLayout,
    pub(crate) storage_images: vk::DescriptorSetLayout,
    pub(crate) acceleration_structures: Option<vk::DescriptorSetLayout>,
}

#[allow(dead_code)]
pub(crate) struct DescriptorSetBuffer {
    pub(crate) buffer: vk::Buffer,
    pub(crate) allocation: Allocation<VulkanMemory>,
    pub(crate) mapped_slab: MappedAllocation,
    pub(crate) device_address: vk::DeviceAddress,
    pub(crate) size: u64,
    pub(crate) layout: vk::DescriptorSetLayout,
}

impl BindlessDescriptors {
    /// Create BindlessDescriptors from DeviceHandles (used during device creation)
    pub fn new_from_handles(
        handles: &DeviceHandles,
        allocator: &Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
        properties: DescriptorBufferProperties,
    ) -> Result<Self, ResourceError> {
        let (samplers, sampler_offset) = unsafe {
            let layout_size = handles
                .descriptor_buffer_ext
                .get_descriptor_set_layout_size(properties.samplers);
            let binding_offset = handles
                .descriptor_buffer_ext
                .get_descriptor_set_layout_binding_offset(properties.samplers, 0);
            let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
            let usage = vk::BufferUsageFlags::SAMPLER_DESCRIPTOR_BUFFER_EXT;
            let buffer = DescriptorSetBuffer::allocate_from_handles(
                handles,
                allocator.clone(),
                aligned_size,
                usage,
                properties.samplers,
            )?;
            (buffer, binding_offset)
        };

        let (sampled_images, sampled_image_offset) = unsafe {
            let layout_size = handles
                .descriptor_buffer_ext
                .get_descriptor_set_layout_size(properties.sampled_images);
            let binding_offset = handles
                .descriptor_buffer_ext
                .get_descriptor_set_layout_binding_offset(properties.sampled_images, 0);
            let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
            let usage = vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT;
            let buffer = DescriptorSetBuffer::allocate_from_handles(
                handles,
                allocator.clone(),
                aligned_size,
                usage,
                properties.sampled_images,
            )?;
            (buffer, binding_offset)
        };

        let (storage_images, storage_offset) = unsafe {
            let layout_size = handles
                .descriptor_buffer_ext
                .get_descriptor_set_layout_size(properties.storage_images);
            let binding_offset = handles
                .descriptor_buffer_ext
                .get_descriptor_set_layout_binding_offset(properties.storage_images, 0);
            let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
            let usage = vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT;
            let buffer = DescriptorSetBuffer::allocate_from_handles(
                handles,
                allocator.clone(),
                aligned_size,
                usage,
                properties.storage_images,
            )?;
            (buffer, binding_offset)
        };

        let (acceleration_structures, accel_offset) = if let Some(accel_layout) = properties.acceleration_structures {
            unsafe {
                let layout_size = handles
                    .descriptor_buffer_ext
                    .get_descriptor_set_layout_size(accel_layout);
                let binding_offset = handles
                    .descriptor_buffer_ext
                    .get_descriptor_set_layout_binding_offset(accel_layout, 0);
                let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
                let usage = vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT;
                let buffer = DescriptorSetBuffer::allocate_from_handles(
                    handles,
                    allocator.clone(),
                    aligned_size,
                    usage,
                    accel_layout,
                )?;
                (Some(buffer), binding_offset)
            }
        } else {
            (None, 0)
        };

        Ok(Self {
            device: handles.device.clone(),
            allocator: allocator.clone(),
            properties,
            samplers,
            sampler_offset,
            sampled_images,
            sampled_image_offset,
            storage_images,
            storage_image_offset: storage_offset,
            acceleration_structures,
            accel_struct_offset: accel_offset,
            cleaned_up: false,
        })
    }

    pub(crate) fn write_sampler(
        &mut self,
        ext: &ash::ext::descriptor_buffer::Device,
        index: u32,
        sampler: vk::Sampler,
    ) {
        assert!(
            index < self.properties.max_samplers,
            "Sampler index {} out of bounds (max {})",
            index,
            self.properties.max_samplers
        );

        let descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::SAMPLER)
            .data(vk::DescriptorDataEXT { p_sampler: &sampler });

        let offset = self.sampler_offset as usize + (index as usize * self.properties.sampler_size);

        debug_assert!(
            offset + self.properties.sampler_size <= self.samplers.size as usize,
            "Sampler write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index,
            offset,
            self.properties.sampler_size,
            self.samplers.size
        );

        unsafe {
            let dst = self.samplers.mapped_slab.base_ptr_mut().add(offset);
            ext.get_descriptor(
                &descriptor_info,
                std::slice::from_raw_parts_mut(dst, self.properties.sampler_size),
            );
        }
    }

    pub fn write_sampled_image(
        &mut self,
        ext: &ash::ext::descriptor_buffer::Device,
        index: u32,
        image_view: vk::ImageView,
        layout: vk::ImageLayout,
    ) {
        Self::write_image_descriptor(
            ext,
            self.properties.num_images,
            index,
            image_view,
            layout,
            vk::DescriptorType::SAMPLED_IMAGE,
            self.sampled_image_offset,
            self.properties.sampled_image_size,
            &mut self.sampled_images,
        );
    }

    pub fn write_storage_image(
        &mut self,
        ext: &ash::ext::descriptor_buffer::Device,
        index: u32,
        image_view: vk::ImageView,
        layout: vk::ImageLayout,
    ) {
        Self::write_image_descriptor(
            ext,
            self.properties.num_images,
            index,
            image_view,
            layout,
            vk::DescriptorType::STORAGE_IMAGE,
            self.storage_image_offset,
            self.properties.storage_image_size,
            &mut self.storage_images,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn write_image_descriptor(
        ext: &ash::ext::descriptor_buffer::Device,
        num_images: u32,
        index: u32,
        image_view: vk::ImageView,
        layout: vk::ImageLayout,
        descriptor_type: vk::DescriptorType,
        binding_offset: u64,
        descriptor_size: usize,
        buffer: &mut DescriptorSetBuffer,
    ) {
        assert!(
            index < num_images,
            "Image index {} out of bounds (max {})",
            index,
            num_images
        );

        let image_info = vk::DescriptorImageInfo::default()
            .image_view(image_view)
            .image_layout(layout);
        let descriptor_data = match descriptor_type {
            vk::DescriptorType::SAMPLED_IMAGE => vk::DescriptorDataEXT {
                p_sampled_image: &image_info,
            },
            vk::DescriptorType::STORAGE_IMAGE => vk::DescriptorDataEXT {
                p_storage_image: &image_info,
            },
            _ => unreachable!("unsupported image descriptor type"),
        };
        let descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(descriptor_type)
            .data(descriptor_data);
        let offset = binding_offset as usize + (index as usize * descriptor_size);

        debug_assert!(
            offset + descriptor_size <= buffer.size as usize,
            "Image write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index,
            offset,
            descriptor_size,
            buffer.size
        );

        unsafe {
            let dst = buffer.mapped_slab.base_ptr_mut().add(offset);
            ext.get_descriptor(&descriptor_info, std::slice::from_raw_parts_mut(dst, descriptor_size));
        }
    }

    #[allow(dead_code)]
    pub fn write_acceleration_structure(
        &mut self,
        ext: &ash::ext::descriptor_buffer::Device,
        index: u32,
        accel_struct_address: vk::DeviceAddress,
    ) {
        let Some(ref mut accel_buffer) = self.acceleration_structures else {
            return; // Acceleration structures not supported
        };

        assert!(
            index < self.properties.num_acceleration_structures,
            "Acceleration structure index {} out of bounds (max {})",
            index,
            self.properties.num_acceleration_structures
        );

        let descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
            .data(vk::DescriptorDataEXT {
                acceleration_structure: accel_struct_address,
            });

        let offset = self.accel_struct_offset as usize + (index as usize * self.properties.acceleration_structure_size);

        debug_assert!(
            offset + self.properties.acceleration_structure_size <= accel_buffer.size as usize,
            "Acceleration structure write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index,
            offset,
            self.properties.acceleration_structure_size,
            accel_buffer.size
        );

        unsafe {
            let dst = accel_buffer.mapped_slab.base_ptr_mut().add(offset);
            ext.get_descriptor(
                &descriptor_info,
                std::slice::from_raw_parts_mut(dst, self.properties.acceleration_structure_size),
            );
        }
    }
}

impl Drop for BindlessDescriptors {
    fn drop(&mut self) {
        // Skip if already cleaned up (e.g., by DeviceContext::drop)
        if self.cleaned_up {
            return;
        }

        // Destroy descriptor set buffers (each destroys its buffer + layout)
        let _ = self.samplers.destroy(&self.device, self.allocator.clone());
        let _ = self.sampled_images.destroy(&self.device, self.allocator.clone());
        let _ = self.storage_images.destroy(&self.device, self.allocator.clone());
        if let Some(ref accel) = self.acceleration_structures {
            let _ = accel.destroy(&self.device, self.allocator.clone());
        }
    }
}

impl DescriptorBufferProperties {
    pub(crate) fn build(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        enable_acceleration_structures: bool,
    ) -> Result<Self, ResourceError> {
        let mut props = vk::PhysicalDeviceDescriptorBufferPropertiesEXT::default();
        let mut props2 = vk::PhysicalDeviceProperties2::default().push(&mut props);
        unsafe { instance.get_physical_device_properties2(physical_device, &mut props2) };

        const MAX_SAMPLERS: u32 = 2048;
        const MAX_IMAGES: u32 = 65536; // 2^16
        const MAX_ACCELERATION_STRUCTURES: u32 = 64;

        let max_samplers = props.max_sampler_descriptor_buffer_bindings.min(MAX_SAMPLERS);
        let num_images = props
            .max_resource_descriptor_buffer_range
            .min(MAX_IMAGES as u64)
            .min(u32::MAX as u64) as u32;

        // Set 0: Samplers
        let samplers_layout = {
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(max_samplers)
                .stage_flags(vk::ShaderStageFlags::ALL)];

            let binding_flags = [vk::DescriptorBindingFlags::PARTIALLY_BOUND];
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push(&mut flags_info);

            unsafe { device.create_descriptor_set_layout(&layout_info, None)? }
        };

        // Set 1: Sampled images
        let sampled_images_layout = {
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(num_images)
                .stage_flags(vk::ShaderStageFlags::ALL)];

            let binding_flags = [vk::DescriptorBindingFlags::PARTIALLY_BOUND];
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push(&mut flags_info);

            unsafe { device.create_descriptor_set_layout(&layout_info, None)? }
        };

        // Set 2: Storage images
        let storage_images_layout = {
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(num_images)
                .stage_flags(vk::ShaderStageFlags::ALL)];

            let binding_flags = [vk::DescriptorBindingFlags::PARTIALLY_BOUND];
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push(&mut flags_info);

            unsafe { device.create_descriptor_set_layout(&layout_info, None)? }
        };

        // Set 3 (optional): Acceleration structures
        let acceleration_structures_layout = if enable_acceleration_structures {
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
                .descriptor_count(MAX_ACCELERATION_STRUCTURES)
                .stage_flags(vk::ShaderStageFlags::ALL)];

            let binding_flags = [vk::DescriptorBindingFlags::PARTIALLY_BOUND];
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push(&mut flags_info);

            Some(unsafe { device.create_descriptor_set_layout(&layout_info, None)? })
        } else {
            None
        };

        Ok(Self {
            max_samplers,
            num_images,
            num_acceleration_structures: if enable_acceleration_structures {
                MAX_ACCELERATION_STRUCTURES
            } else {
                0
            },
            sampler_size: props.sampler_descriptor_size,
            sampled_image_size: props.sampled_image_descriptor_size,
            storage_image_size: props.storage_image_descriptor_size,
            acceleration_structure_size: props.acceleration_structure_descriptor_size,
            offset_alignment: props.descriptor_buffer_offset_alignment,
            samplers: samplers_layout,
            sampled_images: sampled_images_layout,
            storage_images: storage_images_layout,
            acceleration_structures: acceleration_structures_layout,
        })
    }
}

impl DescriptorSetBuffer {
    fn allocate_from_handles(
        handles: &DeviceHandles,
        allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
        size: u64,
        usage: vk::BufferUsageFlags,
        descriptor_set_layout: vk::DescriptorSetLayout,
    ) -> Result<Self, ResourceError> {
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { handles.device.create_buffer(&buffer_create_info, None)? };

        let mut allocator = allocator.write().expect("allocator lock poisoned");
        // Use dedicated allocation to ensure correct memory type for descriptor buffers
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: "Descriptor Buffer",
            location: crate::MemoryLocation::CpuToGpu,
            layout: allocate::MemoryLayout::Linear,
            scheme: allocate::AllocationScheme::DedicatedBuffer(buffer),
        })?;

        unsafe {
            handles
                .device
                .bind_buffer_memory(buffer, allocation.memory().device_memory, allocation.offset() as _)?
        };

        let device_address = unsafe {
            handles
                .device
                .get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(buffer))
        };

        let mapped_slab = allocation.mapped_slab().ok_or(ResourceError::BufferNotMappable)?;
        let size = allocation.size() as u64;

        Ok(DescriptorSetBuffer {
            buffer,
            allocation,
            mapped_slab,
            device_address,
            size,
            layout: descriptor_set_layout,
        })
    }

    pub fn destroy(
        &self,
        device: &ash::Device,
        allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
    ) -> Result<(), ResourceError> {
        let mut allocator = allocator.write().expect("allocator lock poisoned");
        allocator.free(self.allocation.clone())?;

        unsafe {
            device.destroy_buffer(self.buffer, None);
            device.destroy_descriptor_set_layout(self.layout, None);
        }

        Ok(())
    }
}
