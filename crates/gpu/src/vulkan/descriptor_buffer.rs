//! Descriptor buffer management for bindless textures.
//!
//! This module implements VK_EXT_descriptor_buffer-based bindless textures,
//! where texture descriptors are stored in a GPU buffer that can be indexed
//! directly in shaders using the texture's generational handle index.

use std::{error::Error, sync::{Arc, RwLock}};
use ash::vk;
use presser::Slab;

use crate::{
    BorderColor,
    allocate::{self, allocation::{Allocation, MappedAllocation}},
    types::{CompareOp, Filter, MipmapMode, SamplerDesc, WrapMode},
    vulkan::allocate::{VulkanAllocator, VulkanMemory},
};

use super::instance::DeviceHandles;

/// Default sampler configurations for common use cases.
///
/// These samplers are created when no custom samplers are provided:
/// - Index 0: Linear filtering with repeat wrapping
/// - Index 1: Linear filtering with clamp-to-edge
/// - Index 2: Nearest filtering with repeat wrapping
/// - Index 3: Nearest filtering with clamp-to-edge
/// - Index 4: Linear filtering with mirrored repeat
/// - Index 5: Linear filtering with clamp-to-edge and anisotropic filtering (8x)
/// - Index 6: Linear filtering with clamp-to-edge and anisotropic filtering (16x)
/// - Index 7: Shadow map comparison sampler (less-or-equal)
pub const DEFAULT_SAMPLER_COUNT: usize = 8;
const DEFAULT_SAMPLERS: [SamplerDesc; DEFAULT_SAMPLER_COUNT] = [
    // 0: LinearRepeat
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::Repeat,
        compare_op: None,
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 1: LinearClamp
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::ClampToEdge,
        compare_op: None,
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 2: NearestRepeat
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Nearest,
        min_filter: Filter::Nearest,
        mipmap_mode: MipmapMode::Nearest,
        wrap_mode: WrapMode::Repeat,
        compare_op: None,
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 3: NearestClamp
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Nearest,
        min_filter: Filter::Nearest,
        mipmap_mode: MipmapMode::Nearest,
        wrap_mode: WrapMode::ClampToEdge,
        compare_op: None,
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 4: LinearMirror
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::MirroredRepeat,
        compare_op: None,
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 5: LinearClampAniso8x
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::ClampToEdge,
        compare_op: None,
        anisotropy: Some(8.0),
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 6: LinearClampAniso16x
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::ClampToEdge,
        compare_op: None,
        anisotropy: Some(16.0),
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
    // 7: ShadowCompare
    SamplerDesc {
        debug_name: None,
        mag_filter: Filter::Linear,
        min_filter: Filter::Linear,
        mipmap_mode: MipmapMode::Linear,
        wrap_mode: WrapMode::ClampToEdge,
        compare_op: Some(CompareOp::LessOrEqual),
        anisotropy: None,
        lod_clamp: None,
        lod_bias: None,
        border_color: BorderColor::OpaqueBlack,
    },
];

pub(crate) struct BindlessDescriptors {
    device: ash::Device,
    allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
    pub(crate) properties: DescriptorBufferProperties,
    /// Set 0: Samplers (binding 0) + Sampled images (binding 1)
    pub(crate) sampler_and_images: DescriptorSetBuffer,
    pub(crate) sampler_offset: u64,
    pub(crate) sampled_image_offset: u64,
    /// Set 1: Storage images (binding 0)
    pub(crate) storage_images: DescriptorSetBuffer,
    pub(crate) storage_image_offset: u64,
    /// Set 2: Acceleration structures (binding 0) - optional, only if extension is supported
    pub(crate) acceleration_structures: Option<DescriptorSetBuffer>,
    pub(crate) accel_struct_offset: u64,
    /// Flag to track if resources have already been cleaned up
    pub(crate) cleaned_up: bool,
}

/// Descriptor buffer properties cached from the physical device
/// Note: Some fields are for future descriptor write optimization.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct DescriptorBufferProperties {
    pub(crate) num_samplers: u32,
    pub(crate) num_images: u32,
    pub(crate) num_acceleration_structures: u32,
    pub(crate) sampler_size: usize,
    pub(crate) sampled_image_size: usize,
    pub(crate) storage_image_size: usize,
    pub(crate) acceleration_structure_size: usize,
    pub(crate) offset_alignment: u64,
    pub(crate) sampler_and_images: vk::DescriptorSetLayout,
    pub(crate) storage_images: vk::DescriptorSetLayout,
    pub(crate) acceleration_structures: Option<vk::DescriptorSetLayout>,
    pub(crate) samplers: Vec<vk::Sampler>,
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
    ) -> Result<Self, Box<dyn Error>> {
        let (sampler_and_images, sampler_offset, image_offset) = unsafe {
            let layout_size = handles.descriptor_buffer_ext.get_descriptor_set_layout_size(properties.sampler_and_images);
            let sampler_offset = handles.descriptor_buffer_ext.get_descriptor_set_layout_binding_offset(properties.sampler_and_images, 0);
            let image_offset = handles.descriptor_buffer_ext.get_descriptor_set_layout_binding_offset(properties.sampler_and_images, 1);
            let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
            let usage = vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT | vk::BufferUsageFlags::SAMPLER_DESCRIPTOR_BUFFER_EXT;
            let buffer = DescriptorSetBuffer::allocate_from_handles(handles, allocator.clone(), aligned_size, usage, properties.sampler_and_images)?;
            (buffer, sampler_offset, image_offset)
        };

        let (storage_images, storage_offset) = unsafe {
            let layout_size = handles.descriptor_buffer_ext.get_descriptor_set_layout_size(properties.storage_images);
            let binding_offset = handles.descriptor_buffer_ext.get_descriptor_set_layout_binding_offset(properties.storage_images, 0);
            let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
            let usage = vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT;
            let buffer = DescriptorSetBuffer::allocate_from_handles(handles, allocator.clone(), aligned_size, usage, properties.storage_images)?;
            (buffer, binding_offset)
        };

        let (acceleration_structures, accel_offset) = if let Some(accel_layout) = properties.acceleration_structures {
            unsafe {
                let layout_size = handles.descriptor_buffer_ext.get_descriptor_set_layout_size(accel_layout);
                let binding_offset = handles.descriptor_buffer_ext.get_descriptor_set_layout_binding_offset(accel_layout, 0);
                let aligned_size = layout_size.next_multiple_of(properties.offset_alignment);
                let usage = vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT;
                let buffer = DescriptorSetBuffer::allocate_from_handles(handles, allocator.clone(), aligned_size, usage, accel_layout)?;
                (Some(buffer), binding_offset)
            }
        } else {
            (None, 0)
        };

        let mut result = Self {
            device: handles.device.clone(),
            allocator: allocator.clone(),
            properties,
            sampler_and_images,
            sampler_offset: sampler_offset,
            sampled_image_offset: image_offset,
            acceleration_structures,
            accel_struct_offset: accel_offset,
            storage_images,
            storage_image_offset: storage_offset,
            cleaned_up: false,
        };

        let count = result.properties.samplers.len();
        for i in 0..count {
            let sampler = result.properties.samplers[i];
            result.write_sampler(&handles.descriptor_buffer_ext, i as u32, sampler);
        }

        Ok(result)
    }
    
    pub fn write_sampler(
        &mut self,
        ext: &ash::ext::descriptor_buffer::Device,
        index: u32,
        sampler: vk::Sampler,
    ) {
        assert!(
            index < self.properties.num_samplers,
            "Sampler index {} out of bounds (max {})",
            index, self.properties.num_samplers
        );

        let descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::SAMPLER)
            .data(vk::DescriptorDataEXT { p_sampler: &sampler });

        let offset = self.sampler_offset as usize
            + (index as usize * self.properties.sampler_size);

        debug_assert!(
            offset + self.properties.sampler_size <= self.sampler_and_images.size as usize,
            "Sampler write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index, offset, self.properties.sampler_size, self.sampler_and_images.size
        );

        unsafe {
            let dst = self.sampler_and_images.mapped_slab.base_ptr_mut().add(offset);
            ext.get_descriptor(
                &descriptor_info,
                std::slice::from_raw_parts_mut(dst, self.properties.sampler_size),
            );
        }
    }
    
    pub fn write_image(
        &mut self,
        ext: &ash::ext::descriptor_buffer::Device,
        index: u32,
        image_view: vk::ImageView,
        layout: vk::ImageLayout,
    ) {
        assert!(
            index < self.properties.num_images,
            "Image index {} out of bounds (max {})",
            index, self.properties.num_images
        );

        let image_info = vk::DescriptorImageInfo::default()
            .image_view(image_view)
            .image_layout(layout);

        let sampled_descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::SAMPLED_IMAGE)
            .data(vk::DescriptorDataEXT { p_sampled_image: &image_info });

        let storage_descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::STORAGE_IMAGE)
            .data(vk::DescriptorDataEXT { p_storage_image: &image_info });

        let sampled_offset = self.sampled_image_offset as usize
            + (index as usize * self.properties.sampled_image_size);

        let storage_offset = self.storage_image_offset as usize
            + (index as usize * self.properties.storage_image_size);

        debug_assert!(
            sampled_offset + self.properties.sampled_image_size <= self.sampler_and_images.size as usize,
            "Sampled image write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index, sampled_offset, self.properties.sampled_image_size, self.sampler_and_images.size
        );
        debug_assert!(
            storage_offset + self.properties.storage_image_size <= self.storage_images.size as usize,
            "Storage image write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index, storage_offset, self.properties.storage_image_size, self.storage_images.size
        );

        unsafe {
            let sampled_dst = self.sampler_and_images.mapped_slab.base_ptr_mut().add(sampled_offset);
            let storage_dst = self.storage_images.mapped_slab.base_ptr_mut().add(storage_offset);

            ext.get_descriptor(
                &sampled_descriptor_info,
                std::slice::from_raw_parts_mut(sampled_dst, self.properties.sampled_image_size),
            );
            ext.get_descriptor(
                &storage_descriptor_info,
                std::slice::from_raw_parts_mut(storage_dst, self.properties.storage_image_size),
            );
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
            index, self.properties.num_acceleration_structures
        );

        let descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
            .data(vk::DescriptorDataEXT { acceleration_structure: accel_struct_address });

        let offset = self.accel_struct_offset as usize
            + (index as usize * self.properties.acceleration_structure_size);

        debug_assert!(
            offset + self.properties.acceleration_structure_size <= accel_buffer.size as usize,
            "Acceleration structure write at index {} overflows buffer (offset {} + size {} > buffer size {})",
            index, offset, self.properties.acceleration_structure_size, accel_buffer.size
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

        // Destroy samplers
        for &sampler in &self.properties.samplers {
            unsafe { self.device.destroy_sampler(sampler, None); }
        }

        // Destroy descriptor set buffers (each destroys its buffer + layout)
        let _ = self.sampler_and_images.destroy(
            &self.device,
            self.allocator.clone(),
        );
        let _ = self.storage_images.destroy(
            &self.device,
            self.allocator.clone(),
        );
        if let Some(ref accel) = self.acceleration_structures {
            let _ = accel.destroy(
                &self.device,
                self.allocator.clone(),
            );
        }
    }
}

impl DescriptorBufferProperties {
    pub(crate) fn build(
        instance: &ash::Instance,
        device: &ash::Device,
        physical_device: vk::PhysicalDevice,
        sampler_descs: Option<&[SamplerDesc]>,
        enable_acceleration_structures: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let mut props = vk::PhysicalDeviceDescriptorBufferPropertiesEXT::default();
        let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut props);
        unsafe { instance.get_physical_device_properties2(physical_device, &mut props2) };

        const MAX_SAMPLERS: u32 = 32;
        const MAX_IMAGES: u32 = 65536; // 2^16
        const MAX_ACCELERATION_STRUCTURES: u32 = 64;

        let num_samplers = props.max_sampler_descriptor_buffer_bindings.min(MAX_SAMPLERS);
        let num_images = props.max_resource_descriptor_buffer_range.min(MAX_IMAGES as u64).min(u32::MAX as u64) as u32;

        let samplers = sampler_descs
            .unwrap_or(&DEFAULT_SAMPLERS)
            .iter()
            .map(|desc| {
                let create_info = vk::SamplerCreateInfo::default()
                    .mag_filter(desc.mag_filter.into())
                    .min_filter(desc.min_filter.into())
                    .mipmap_mode(desc.mipmap_mode.into())
                    .address_mode_u(desc.wrap_mode.into())
                    .address_mode_v(desc.wrap_mode.into())
                    .address_mode_w(desc.wrap_mode.into())
                    .anisotropy_enable(desc.anisotropy.is_some())
                    .max_anisotropy(desc.anisotropy.unwrap_or(1.0))
                    .compare_enable(desc.compare_op.is_some())
                    .compare_op(desc.compare_op.map(Into::into).unwrap_or(vk::CompareOp::ALWAYS))
                    .min_lod(desc.lod_clamp.as_ref().map_or(0.0, |r| r.start))
                    .max_lod(desc.lod_clamp.as_ref().map_or(vk::LOD_CLAMP_NONE, |r| r.end))
                    .mip_lod_bias(desc.lod_bias.unwrap_or(0.0))
                    .border_color(desc.border_color.into())
                    .unnormalized_coordinates(false);

                unsafe { device.create_sampler(&create_info, None) }
            })
            .collect::<Result<Vec<_>, vk::Result>>()?;

        let sampler_and_images = {
            let bindings = [
                vk::DescriptorSetLayoutBinding::default()
                    .binding(0)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .descriptor_count(samplers.len() as u32)
                    .stage_flags(vk::ShaderStageFlags::ALL)
                    .immutable_samplers(&samplers),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(1)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .descriptor_count(num_images)
                    .stage_flags(vk::ShaderStageFlags::ALL),
            ];

            let binding_flags = [
                vk::DescriptorBindingFlags::empty(),
                vk::DescriptorBindingFlags::PARTIALLY_BOUND,
            ];

            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
                .binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push_next(&mut flags_info);

            unsafe { device.create_descriptor_set_layout(&layout_info, None)? }
        };

        let storage_images = {
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(num_images)
                .stage_flags(vk::ShaderStageFlags::ALL)];

            let binding_flags = [ vk::DescriptorBindingFlags::PARTIALLY_BOUND ];
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
                .binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push_next(&mut flags_info);

            unsafe { device.create_descriptor_set_layout(&layout_info, None)? }
        };

        let acceleration_structures = if enable_acceleration_structures {
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
                .descriptor_count(MAX_ACCELERATION_STRUCTURES)
                .stage_flags(vk::ShaderStageFlags::ALL)];

            let binding_flags = [ vk::DescriptorBindingFlags::PARTIALLY_BOUND ];
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
                .binding_flags(&binding_flags);

            let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
                .push_next(&mut flags_info);

            Some(unsafe { device.create_descriptor_set_layout(&layout_info, None)? })
        } else {
            None
        };

        Ok(Self {
            num_samplers,
            num_images,
            num_acceleration_structures: if enable_acceleration_structures { MAX_ACCELERATION_STRUCTURES } else { 0 },
            sampler_size: props.sampler_descriptor_size,
            sampled_image_size: props.sampled_image_descriptor_size,
            storage_image_size: props.storage_image_descriptor_size,
            acceleration_structure_size: props.acceleration_structure_descriptor_size,
            offset_alignment: props.descriptor_buffer_offset_alignment as u64,
            sampler_and_images,
            storage_images,
            acceleration_structures,
            samplers,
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
    ) -> Result<Self, Box<dyn Error>> {
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { handles.device.create_buffer(&buffer_create_info, None)? };

        let mut allocator = allocator.write().unwrap();
        // Use dedicated allocation to ensure correct memory type for descriptor buffers
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: "Descriptor Buffer".into(),
            location: crate::MemoryLocation::CpuToGpu,
            layout: allocate::MemoryLayout::Linear,
            scheme: allocate::AllocationScheme::DedicatedBuffer(buffer),
        })?;

        unsafe {
            handles.device.bind_buffer_memory(
                buffer,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        let device_address = unsafe {
            handles.device.get_buffer_device_address(
                &vk::BufferDeviceAddressInfo::default().buffer(buffer)
            )
        };

        let mapped_slab = allocation.mapped_slab().ok_or("Failed to map buffer memory")?;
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
    ) -> Result<(), Box<dyn Error>> {
        let mut allocator = allocator.write().unwrap();
        allocator.free(self.allocation.clone())?;

        unsafe {
            device.destroy_buffer(self.buffer, None);
            device.destroy_descriptor_set_layout(self.layout, None);
        }

        Ok(())
    }
}
