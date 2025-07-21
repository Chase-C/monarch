use ash::vk;
use std::{
    error::Error,
    sync::{Arc, RwLock},
};

use crate::{
    allocate,
    monarch::ResourceManager,
    temp_allocator,
    types,
};

use super::{
    allocate::VulkanAllocator,
    renderer::DeviceShared,
    types::{ VkBindGroup, VkBindGroupLayout, VkBuffer, VkTexture },
    VulkanApi,
};

#[derive(Clone)]
pub struct VulkanResourceManager {
    pub(crate) device:    Arc<DeviceShared>,
    pub(crate) allocator: Arc<RwLock<allocate::Allocator<VulkanAllocator>>>,
}

pub(crate) struct ResourceManagerShared {
    //pub(crate) dispatcher:   Arc<DispatcherShared>,
    pub(crate) transfer_ops: RwLock<TransferOp>,
}

pub(crate) enum TransferOp {
    BufferToBuffer {
        src: types::Handle<types::Buffer>,
        dst: types::Handle<types::Buffer>,
    },
    BufferToTexture {
        src: types::Handle<types::Buffer>,
        dst: types::Handle<types::Texture>,
    },
}

impl ResourceManager for VulkanResourceManager {
    type A = VulkanApi;

    fn create_bind_group_layout(
        &self,
        layout_desc: &types::BindGroupLayoutDesc,
    ) -> Result<types::Handle<types::BindGroupLayout>, Box<dyn Error>> {
        let mut bindings = layout_desc.bindings
            .iter()
            .enumerate()
            .map(|(i, binding)| vk::DescriptorSetLayoutBinding {
                binding:          i as _,
                descriptor_type:  binding.binding_type.into(),
                descriptor_count: binding.count,
                stage_flags:      binding.shader_stage.into(),
                ..Default::default()
            })
            .collect::<Vec<_>>();

        let mut layout_create_info = vk::DescriptorSetLayoutCreateInfo::default();
        let mut layout_binding_flags;
        let mut flags_create_info;

        if let Some(variable_binding) = layout_desc.variable_binding {
            bindings.push(vk::DescriptorSetLayoutBinding {
                binding:          layout_desc.bindings.len() as _,
                descriptor_type:  variable_binding.binding_type.into(),
                descriptor_count: variable_binding.count,
                stage_flags:      variable_binding.shader_stage.into(),
                ..Default::default()
            });

            layout_binding_flags = layout_desc.bindings.iter()
                .map(|_| { vk::DescriptorBindingFlags::empty() })
                .collect::<Vec<_>>();

            layout_binding_flags.push(
                // Use a variable number of descriptors in an array
                vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT |
                // Can update a descriptor while its still bound to a command buffer
                vk::DescriptorBindingFlags::UPDATE_AFTER_BIND |
                // Can update a bound descriptor while its command buffer is executing
                vk::DescriptorBindingFlags::UPDATE_UNUSED_WHILE_PENDING |
                // A descriptor only needs to be in bounds if it is in use by a shader
                vk::DescriptorBindingFlags::PARTIALLY_BOUND,
            );

            flags_create_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&layout_binding_flags);
            layout_create_info = layout_create_info
                .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
                .push_next(&mut flags_create_info);
        }

        layout_create_info = layout_create_info.bindings(&bindings);
        let descriptor_set_layout = unsafe {
            self.device.device.create_descriptor_set_layout(&layout_create_info, None)?
        };

        let descriptor_counts = bindings.iter()
            .map(|binding| binding.descriptor_count)
            .collect();

        let mut resources = self.device.resources.write().unwrap();
        let key = resources.bind_group_layouts.insert(VkBindGroupLayout {
            descriptor_set_layout,
            descriptor_counts,
            update_after_bind: layout_desc.variable_binding.is_some(),
        });

        Ok(types::Handle::new(key))
    }

    fn create_bind_group(
        &self,
        bind_group_desc: &types::BindGroupDesc,
    ) -> Result<types::Handle<types::BindGroup>, Box<dyn Error>> {
        let resources = self.device.resources.read().unwrap();
        let bind_group_layout = resources.bind_group_layouts
            .get(bind_group_desc.layout.key)
            .ok_or("Unable to find bind group layout")?;

        if bind_group_desc.bindings.len() != bind_group_layout.descriptor_counts.len() {
            return Err("Bind group layout and bind group descriptor have different number of bindings".into());
        }

        let descriptor_pool_sizes = std::iter::zip(
            bind_group_desc.bindings.iter(),
            bind_group_layout.descriptor_counts.iter(),
        ).map(|(binding, descriptor_count)| vk::DescriptorPoolSize {
            ty: binding.get_type().into(),
            descriptor_count: *descriptor_count,
        })
        .collect::<Vec<_>>();

        let mut descriptor_pool_create_info = vk::DescriptorPoolCreateInfo::default()
            .pool_sizes(&descriptor_pool_sizes)
            .max_sets(1);

        if bind_group_layout.update_after_bind {
            descriptor_pool_create_info = descriptor_pool_create_info
                .flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND);
        }

        let descriptor_pool = unsafe {
            self.device.device.create_descriptor_pool(&descriptor_pool_create_info, None)?
        };

        let mut variable_allocate_info = vk::DescriptorSetVariableDescriptorCountAllocateInfo::default()
            .descriptor_counts(&bind_group_layout.descriptor_counts);

        let set_layouts = [ bind_group_layout.descriptor_set_layout ];
        let descriptor_set_allocate_info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(descriptor_pool)
            .set_layouts(&set_layouts)
            .push_next(&mut variable_allocate_info);

        let descriptor_set = unsafe {
            self.device.device.allocate_descriptor_sets(&descriptor_set_allocate_info)?[0]
        };

        let mut resources = self.device.resources.write().unwrap();
        let key = resources.bind_groups.insert(VkBindGroup {
            descriptor_pool,
            descriptor_set,
        });

        Ok(types::Handle::new(key))
    }

    fn create_shader(
        &mut self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        match shader_desc {
            types::ShaderDesc::Graphics { 
                debug_name: _, 
                vertex_shader, 
                fragment_shader, 
                bind_groups, 
                graphics_state 
            } => {
                self.create_graphics_pipeline(vertex_shader, fragment_shader, bind_groups, graphics_state)
            },
            types::ShaderDesc::Compute { 
                debug_name: _, 
                compute_shader: _, 
                bind_groups: _ 
            } => {
                Err("Compute shaders not yet implemented".into())
            },
            types::ShaderDesc::Mesh { 
                debug_name: _, 
                task_shader: _, 
                mesh_shader: _, 
                fragment_shader: _, 
                bind_groups: _, 
                graphics_state: _ 
            } => {
                Err("Mesh shaders not yet implemented".into())
            },
        }
    }


    fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, Box<dyn Error>> {
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(buffer_desc.size as u64)
            .usage(buffer_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe {
            self.device.device.create_buffer(&buffer_create_info, None)?
        };

        let mut allocator = self.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name:     &buffer_desc.debug_name.clone().unwrap_or("Unnamed Buffer".into()),
            location: buffer_desc.location.into(),
            layout:   allocate::MemoryLayout::Linear,
            scheme:   allocate::AllocationScheme::ManagedBuffer(buffer),
        })?;

        unsafe {
            self.device.device.bind_buffer_memory(
                buffer,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        let size      = allocation.size() as u64;
        let vk_buffer = VkBuffer { buffer, allocation: Some(allocation), size };
        let key       = self.device.resources.write().unwrap().buffers.insert(vk_buffer);

        Ok(types::Handle::new(key))
    }

    fn create_texture(
        &mut self,
        texture_desc: &types::TextureDesc,
    ) -> Result<types::Handle<types::Texture>, Box<dyn Error>> {
        let (image_type, view_type) = if texture_desc.dimensions[2] > 1 {
            (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D)
        } else if texture_desc.dimensions[1] > 1 {
            (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D)
        } else {
            (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D)
        };

        let image_create_info = vk::ImageCreateInfo::default()
            .image_type(image_type)
            .format(texture_desc.format.into())
            .extent(vk::Extent3D {
                width:  texture_desc.dimensions[0],
                height: texture_desc.dimensions[1],
                depth:  texture_desc.dimensions[2],
            })
            .mip_levels(texture_desc.mip_levels)
            //.array_layers(image_desc.array_layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(texture_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let image = unsafe {
            self.device.device.create_image(&image_create_info, None)?
        };

        let mut allocator = self.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name:     &texture_desc.debug_name.clone().unwrap_or("Unnamed Texture".into()),
            location: allocate::MemoryLocation::GpuOnly,
            layout:   allocate::MemoryLayout::Tiled,
            scheme:   allocate::AllocationScheme::ManagedImage(image),
        })?;

        unsafe {
            self.device.device.bind_image_memory(
                image,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        let image_view_create_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(view_type)
            .format(texture_desc.format.into())
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: texture_desc.mip_levels,
                base_array_layer: 0,
                layer_count: 1,
            });

        let image_view = unsafe {
            self.device.device.create_image_view(&image_view_create_info, None)?
        };

        let sampler = texture_desc.sampler.as_ref().map(|sampler_desc| {
            let sampler_create_info = vk::SamplerCreateInfo::default()
                .mag_filter(sampler_desc.mag_filter.into())
                .min_filter(sampler_desc.min_filter.into())
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .address_mode_u(sampler_desc.wrap_mode.into())
                .address_mode_v(sampler_desc.wrap_mode.into())
                .address_mode_w(sampler_desc.wrap_mode.into())
                .anisotropy_enable(sampler_desc.enable_anisotropy)
                .max_anisotropy(16.0)
                .border_color(vk::BorderColor::INT_OPAQUE_BLACK)
                .unnormalized_coordinates(false)
                .compare_enable(sampler_desc.compare_op.is_some())
                .compare_op(sampler_desc.compare_op.unwrap_or(types::CompareOp::Always).into())
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .min_lod(0.0)
                .max_lod(0.0)
                .mip_lod_bias(0.0);

            unsafe {
                self.device.device.create_sampler(&sampler_create_info, None)
            }
        }).transpose()?;

        let texture = VkTexture {
            image,
            image_view,
            format: texture_desc.format.into(),
            sampler,
            allocation:      Some(allocation),
            swapchain_image: false,
        };

        let key = self.device.resources.write().unwrap().textures.insert(texture);
        Ok(types::Handle::new(key))
    }

    fn create_semaphore(
        &mut self,
        semaphore_desc: &types::SemaphoreDesc,
    ) -> Result<types::Handle<types::Semaphore>, Box<dyn Error>> {
         let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(semaphore_desc.initial_value);
            
        let semaphore_info = vk::SemaphoreCreateInfo::default().push_next(&mut timeline_info);
        let semaphore = unsafe {
            self.device.device.create_semaphore(&semaphore_info, None)?
        };

        let key = self.device.resources.write().unwrap().semaphores.insert(semaphore);
        Ok(types::Handle::new(key))
    }

    fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice:  &[T],
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.device.resources.read().unwrap();
        let buffer    = resources.buffers.get(buffer.key).unwrap();

        if let Some(mut slab) = buffer.allocation.as_ref().and_then(|alloc| alloc.mapped_slab()) {
            presser::copy_from_slice_to_offset(slice, &mut slab, 0)?;
        } else {
            return Err("Buffer is not mappable".into());
        }

        Ok(())
    }
}

impl VulkanResourceManager {
    #[allow(dead_code)]
    fn create_graphics_pipeline(
        &mut self,
        vertex_shader: &types::ShaderEntry,
        fragment_shader: &types::ShaderEntry,
        bind_groups: &Vec<types::Handle<types::BindGroupLayout>>,
        graphics_state: &types::GraphicsStateDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        Err("Graphics pipeline creation not implemented in separate impl block yet".into())
    }

    #[allow(dead_code)]
    fn create_compute_pipeline(
        &mut self,
        compute_shader: &types::ShaderEntry,
        bind_groups: &Vec<types::Handle<types::BindGroupLayout>>,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        Err("Compute pipeline creation not implemented in separate impl block yet".into())
    }

    #[allow(dead_code)]
    fn create_mesh_pipeline(
        &mut self,
        task_shader: Option<&types::ShaderEntry>,
        mesh_shader: &types::ShaderEntry,
        fragment_shader: &types::ShaderEntry,
        bind_groups: &Vec<types::Handle<types::BindGroupLayout>>,
        graphics_state: &types::GraphicsStateDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        Err("Mesh pipeline creation not implemented in separate impl block yet".into())
    }
}

impl ResourceManagerShared {
    fn create_temp_buffer(
        &mut self,
        bytes: u32,
    ) -> Result<temp_allocator::TempBuffer, Box<dyn Error>> {
        todo!()
        /*
        let block_size = self.temp_allocators[1].block_size as u64;
        self.temp_allocators[1].allocate(
            bytes,
            256,
            || {
                let buffer_create_info = vk::BufferCreateInfo::builder()
                    .size(block_size)
                    .usage(types::BufferUsage::TransferSrc.into())
                    .sharing_mode(vk::SharingMode::EXCLUSIVE);

                let buffer = unsafe {
                    self.device.create_buffer(&buffer_create_info, None)?
                };

                let allocation = self.allocator.allocate(allocate::AllocationCreateDesc {
                    name:     &"Monarch Temp Buffer",
                    location: types::MemoryLocation::CpuToGpu.into(),
                    layout:   allocate::MemoryLayout::Linear,
                    scheme:   allocate::AllocationScheme::ManagedBuffer(buffer),
                })?;

                unsafe {
                    self.device.bind_buffer_memory(
                        buffer,
                        allocation.memory().device_memory,
                        allocation.offset() as _,
                    )?
                };

                let size      = allocation.size() as u64;
                let vk_buffer = VkBuffer { buffer, allocation: Some(allocation), size };
                let data      = vk_buffer.allocation.as_ref().unwrap().mapped_slab().ok_or("Buffer is not mappable")?;
                let key       = self.resources.write().unwrap().buffers.insert(vk_buffer);

                Ok(temp_allocator::MemoryBlock {
                    buffer: types::Handle::new(key),
                    data,
                })
            },
        )
        */
    }

    /*
    fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.dispatcher.device.resources.read().unwrap();
        let texture   = resources.textures.get(upload_desc.texture.key).unwrap();

        /*
        let staging_buffer = self.create_buffer(&types::BufferDesc {
            debug_name: Some("Staging Buffer".into()),
            size:       upload_desc.data.len() as _,
            usage:      types::BufferUsage::TransferSrc,
            location:   types::MemoryLocation::CpuToGpu,
        })?;

        let staging_buffer = resources.buffers.get(staging_buffer.key).unwrap();

        if let Some(staging_ptr) = staging_buffer.allocation.as_ref().and_then(|alloc| alloc.mapped_ptr()) {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    data.as_ptr(),
                    staging_ptr.as_ptr(),
                    data.len(),
                );
            }
        } else {
            return Err("Buffer is not mappable".into());
        }
        */

        //let mut command_buffer = self.begin_single_time_commands()?;

        let mut barrier = vk::ImageMemoryBarrier::default()
            .image(texture.image)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });

        barrier = barrier
            .src_access_mask(vk::AccessFlags::empty())
            .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL);

        unsafe {
            self.dispatcher.device.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier.build()],
            );
        }

        let mut region = vk::BufferImageCopy::default()
            .buffer_offset(0)
            .buffer_row_length(0)
            .buffer_image_height(0)
            .image_subresource(vk::ImageSub);
    }
    */
}
