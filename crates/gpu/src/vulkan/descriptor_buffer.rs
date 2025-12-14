//! Descriptor buffer management for bindless textures.
//!
//! This module implements VK_EXT_descriptor_buffer-based bindless textures,
//! where texture descriptors are stored in a GPU buffer that can be indexed
//! directly in shaders using the texture's generational handle index.

use std::sync::Arc;

use ash::vk;

use crate::types::{self, Handle};

use super::{
    registry::TextureSlot,
    renderer::{DescriptorBufferProperties, DeviceShared},
};

/// Maximum number of textures that can be bound at once
const MAX_TEXTURES: u32 = 4096;

/// Immutable sampler configurations for common use cases
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
pub(crate) enum SamplerType {
    /// Linear filtering with repeat wrapping
    LinearRepeat = 0,
    /// Linear filtering with clamp-to-edge
    LinearClamp = 1,
    /// Nearest filtering with repeat wrapping
    NearestRepeat = 2,
    /// Nearest filtering with clamp-to-edge
    NearestClamp = 3,
    /// Linear filtering with mirrored repeat
    LinearMirror = 4,
    /// Linear filtering with clamp-to-edge and anisotropic filtering
    LinearClampAniso = 5,
    /// Shadow map comparison sampler (less-or-equal)
    ShadowCompare = 6,
}

impl SamplerType {
    pub const COUNT: usize = 7;
}

/// Manages descriptor buffers for bindless texture access.
///
/// Uses VK_EXT_descriptor_buffer to store sampled image descriptors in a
/// GPU-accessible buffer. Texture indices from Handle<Texture> directly
/// map to descriptor offsets in the buffer.
pub(crate) struct DescriptorBufferManager {
    /// Device reference
    device: Arc<DeviceShared>,

    /// Immutable samplers for common configurations
    samplers: [vk::Sampler; SamplerType::COUNT],

    /// Descriptor buffer for sampled images (double-buffered for frame sync)
    sampled_image_buffers: [vk::Buffer; 2],
    /// Memory backing the descriptor buffers
    sampled_image_memory: [vk::DeviceMemory; 2],
    /// Device addresses of the descriptor buffers
    sampled_image_addresses: [vk::DeviceAddress; 2],
    /// Mapped pointers for CPU writes
    sampled_image_mapped: [*mut u8; 2],

    /// Descriptor set layout for bindless textures
    layout: vk::DescriptorSetLayout,

    /// Current frame index for double buffering (0 or 1)
    frame_index: usize,

    /// Properties from the extension
    props: DescriptorBufferProperties,
}

// SAFETY: Descriptor buffer resources are synchronized by frame index
unsafe impl Send for DescriptorBufferManager {}
unsafe impl Sync for DescriptorBufferManager {}

impl DescriptorBufferManager {
    /// Create a new descriptor buffer manager.
    pub(crate) fn new(device: Arc<DeviceShared>) -> Result<Self, Box<dyn std::error::Error>> {
        let props = device.descriptor_buffer_props;

        // Create immutable samplers
        let samplers = Self::create_samplers(&device)?;

        // Create descriptor set layout for bindless textures
        let layout = Self::create_layout(&device)?;

        // Calculate buffer size for sampled image descriptors
        let descriptor_size = props.sampled_image_descriptor_size;
        let buffer_size = (descriptor_size * MAX_TEXTURES as usize) as vk::DeviceSize;

        // Create double-buffered descriptor buffers
        let (sampled_image_buffers, sampled_image_memory, sampled_image_addresses, sampled_image_mapped) =
            Self::create_descriptor_buffers(&device, buffer_size)?;

        Ok(Self {
            device,
            samplers,
            sampled_image_buffers,
            sampled_image_memory,
            sampled_image_addresses,
            sampled_image_mapped,
            layout,
            frame_index: 0,
            props,
        })
    }

    /// Create immutable samplers for common configurations.
    fn create_samplers(device: &DeviceShared) -> Result<[vk::Sampler; SamplerType::COUNT], vk::Result> {
        let mut samplers = [vk::Sampler::null(); SamplerType::COUNT];

        let configs = [
            // LinearRepeat
            (vk::Filter::LINEAR, vk::SamplerAddressMode::REPEAT, false, false),
            // LinearClamp
            (vk::Filter::LINEAR, vk::SamplerAddressMode::CLAMP_TO_EDGE, false, false),
            // NearestRepeat
            (vk::Filter::NEAREST, vk::SamplerAddressMode::REPEAT, false, false),
            // NearestClamp
            (vk::Filter::NEAREST, vk::SamplerAddressMode::CLAMP_TO_EDGE, false, false),
            // LinearMirror
            (vk::Filter::LINEAR, vk::SamplerAddressMode::MIRRORED_REPEAT, false, false),
            // LinearClampAniso
            (vk::Filter::LINEAR, vk::SamplerAddressMode::CLAMP_TO_EDGE, true, false),
            // ShadowCompare
            (vk::Filter::LINEAR, vk::SamplerAddressMode::CLAMP_TO_EDGE, false, true),
        ];

        for (i, (filter, address_mode, aniso, shadow)) in configs.iter().enumerate() {
            let mut create_info = vk::SamplerCreateInfo::default()
                .mag_filter(*filter)
                .min_filter(*filter)
                .mipmap_mode(if *filter == vk::Filter::LINEAR {
                    vk::SamplerMipmapMode::LINEAR
                } else {
                    vk::SamplerMipmapMode::NEAREST
                })
                .address_mode_u(*address_mode)
                .address_mode_v(*address_mode)
                .address_mode_w(*address_mode)
                .mip_lod_bias(0.0)
                .max_anisotropy(if *aniso { 16.0 } else { 1.0 })
                .anisotropy_enable(*aniso)
                .min_lod(0.0)
                .max_lod(vk::LOD_CLAMP_NONE);

            if *shadow {
                create_info = create_info
                    .compare_enable(true)
                    .compare_op(vk::CompareOp::LESS_OR_EQUAL);
            }

            samplers[i] = unsafe { device.device.create_sampler(&create_info, None)? };
        }

        Ok(samplers)
    }

    /// Create descriptor set layout for bindless textures.
    fn create_layout(device: &DeviceShared) -> Result<vk::DescriptorSetLayout, vk::Result> {
        // Binding for sampled images (variable count, bindless array)
        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(MAX_TEXTURES)
                .stage_flags(vk::ShaderStageFlags::ALL),
        ];

        let binding_flags = [
            vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT
                | vk::DescriptorBindingFlags::PARTIALLY_BOUND
                | vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
                | vk::DescriptorBindingFlags::UPDATE_UNUSED_WHILE_PENDING,
        ];

        let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
            .binding_flags(&binding_flags);

        let create_info = vk::DescriptorSetLayoutCreateInfo::default()
            .bindings(&bindings)
            .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
            .push_next(&mut flags_info);

        unsafe { device.device.create_descriptor_set_layout(&create_info, None) }
    }

    /// Create double-buffered descriptor buffers.
    fn create_descriptor_buffers(
        device: &DeviceShared,
        size: vk::DeviceSize,
    ) -> Result<([vk::Buffer; 2], [vk::DeviceMemory; 2], [vk::DeviceAddress; 2], [*mut u8; 2]), Box<dyn std::error::Error>> {
        let mut buffers = [vk::Buffer::null(); 2];
        let mut memories = [vk::DeviceMemory::null(); 2];
        let mut addresses = [0u64; 2];
        let mut mapped = [std::ptr::null_mut(); 2];

        for i in 0..2 {
            // Create buffer with descriptor buffer usage
            let buffer_create_info = vk::BufferCreateInfo::default()
                .size(size)
                .usage(
                    vk::BufferUsageFlags::SAMPLER_DESCRIPTOR_BUFFER_EXT
                        | vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT
                        | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS
                )
                .sharing_mode(vk::SharingMode::EXCLUSIVE);

            buffers[i] = unsafe { device.device.create_buffer(&buffer_create_info, None)? };

            // Get memory requirements
            let mem_reqs = unsafe { device.device.get_buffer_memory_requirements(buffers[i]) };

            // Find host-visible, host-coherent memory type
            let memory_properties = unsafe {
                device.renderer.instance.get_physical_device_memory_properties(device.physical_device)
            };

            let memory_type_index = Self::find_memory_type(
                &memory_properties,
                mem_reqs.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::HOST_COHERENT
                    | vk::MemoryPropertyFlags::DEVICE_LOCAL,
            ).or_else(|| Self::find_memory_type(
                &memory_properties,
                mem_reqs.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )).ok_or("No suitable memory type for descriptor buffer")?;

            // Allocate memory with device address flag
            let mut alloc_flags = vk::MemoryAllocateFlagsInfo::default()
                .flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);

            let alloc_info = vk::MemoryAllocateInfo::default()
                .allocation_size(mem_reqs.size)
                .memory_type_index(memory_type_index)
                .push_next(&mut alloc_flags);

            memories[i] = unsafe { device.device.allocate_memory(&alloc_info, None)? };

            // Bind memory to buffer
            unsafe { device.device.bind_buffer_memory(buffers[i], memories[i], 0)? };

            // Get device address
            addresses[i] = unsafe {
                device.device.get_buffer_device_address(
                    &vk::BufferDeviceAddressInfo::default().buffer(buffers[i])
                )
            };

            // Map buffer memory
            mapped[i] = unsafe {
                device.device.map_memory(memories[i], 0, size, vk::MemoryMapFlags::empty())?
            } as *mut u8;
        }

        Ok((buffers, memories, addresses, mapped))
    }

    /// Find a memory type that satisfies the requirements.
    fn find_memory_type(
        memory_properties: &vk::PhysicalDeviceMemoryProperties,
        type_filter: u32,
        properties: vk::MemoryPropertyFlags,
    ) -> Option<u32> {
        for i in 0..memory_properties.memory_type_count {
            if (type_filter & (1 << i)) != 0
                && memory_properties.memory_types[i as usize].property_flags.contains(properties)
            {
                return Some(i);
            }
        }
        None
    }

    /// Write a texture descriptor at the given index.
    ///
    /// This writes to the current frame's descriptor buffer.
    pub(crate) fn write_texture(&self, handle: Handle<types::Texture>, slot: &TextureSlot) {
        let index = handle.index() as usize;
        if index >= MAX_TEXTURES as usize {
            return;
        }

        let offset = index * self.props.sampled_image_descriptor_size;
        let descriptor_size = self.props.sampled_image_descriptor_size;

        // Create descriptor info
        let image_info = vk::DescriptorImageInfo::default()
            .image_view(slot.image_view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);

        let descriptor_info = vk::DescriptorGetInfoEXT::default()
            .ty(vk::DescriptorType::SAMPLED_IMAGE)
            .data(vk::DescriptorDataEXT {
                p_sampled_image: &image_info,
            });

        // Write descriptor to buffer
        unsafe {
            let dst = std::slice::from_raw_parts_mut(
                self.sampled_image_mapped[self.frame_index].add(offset),
                descriptor_size,
            );
            self.device.descriptor_buffer_ext.get_descriptor(&descriptor_info, dst);
        }
    }

    /// Advance to the next frame for double buffering.
    pub(crate) fn advance_frame(&mut self) {
        self.frame_index = (self.frame_index + 1) % 2;
    }

    /// Get the descriptor set layout for bindless textures.
    #[allow(dead_code)]
    pub(crate) fn layout(&self) -> vk::DescriptorSetLayout {
        self.layout
    }

    /// Get a sampler by type.
    #[allow(dead_code)]
    pub(crate) fn sampler(&self, sampler_type: SamplerType) -> vk::Sampler {
        self.samplers[sampler_type as usize]
    }

    /// Get the device address of the current frame's sampled image descriptor buffer.
    #[allow(dead_code)]
    pub(crate) fn sampled_image_buffer_address(&self) -> vk::DeviceAddress {
        self.sampled_image_addresses[self.frame_index]
    }

    /// Get the descriptor buffer for the current frame.
    #[allow(dead_code)]
    pub(crate) fn sampled_image_buffer(&self) -> vk::Buffer {
        self.sampled_image_buffers[self.frame_index]
    }

    /// Get the maximum number of textures supported.
    #[allow(dead_code)]
    pub(crate) fn max_textures(&self) -> u32 {
        MAX_TEXTURES
    }

    /// Bind descriptor buffers to a command buffer.
    #[allow(dead_code)]
    pub(crate) unsafe fn bind_descriptor_buffer(
        &self,
        command_buffer: vk::CommandBuffer,
        pipeline_bind_point: vk::PipelineBindPoint,
        pipeline_layout: vk::PipelineLayout,
    ) {
        let buffer_info = vk::DescriptorBufferBindingInfoEXT::default()
            .address(self.sampled_image_addresses[self.frame_index])
            .usage(vk::BufferUsageFlags::SAMPLER_DESCRIPTOR_BUFFER_EXT
                | vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT);

        self.device.descriptor_buffer_ext.cmd_bind_descriptor_buffers(
            command_buffer,
            &[buffer_info],
        );

        // Set descriptor buffer offset for set 0
        let buffer_indices = [0u32];
        let offsets = [0u64];

        self.device.descriptor_buffer_ext.cmd_set_descriptor_buffer_offsets(
            command_buffer,
            pipeline_bind_point,
            pipeline_layout,
            0, // first set
            &buffer_indices,
            &offsets,
        );
    }
}

impl Drop for DescriptorBufferManager {
    fn drop(&mut self) {
        unsafe {
            // Unmap and destroy buffers
            for i in 0..2 {
                self.device.device.unmap_memory(self.sampled_image_memory[i]);
                self.device.device.destroy_buffer(self.sampled_image_buffers[i], None);
                self.device.device.free_memory(self.sampled_image_memory[i], None);
            }

            // Destroy samplers
            for sampler in &self.samplers {
                self.device.device.destroy_sampler(*sampler, None);
            }

            // Destroy layout
            self.device.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
