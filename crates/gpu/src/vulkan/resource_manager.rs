use ash::{util::read_spv, vk};
use ash::vk::Handle as VkHandle;
use std::{
    error::Error,
    ffi::CString,
    io::Cursor,
    sync::{Arc, RwLock},
};

use crate::{allocate, monarch::ResourceManager, temp_allocator, types};

use super::{
    VulkanApi,
    allocate::VulkanAllocator,
    renderer::DeviceShared,
    // Removed unused Vulkan type imports after resource handle refactor
};

#[derive(Clone)]
pub struct VulkanResourceManager {
    pub(crate) device: Arc<DeviceShared>,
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
        let mut bindings = layout_desc
            .bindings
            .iter()
            .enumerate()
            .map(|(i, binding)| vk::DescriptorSetLayoutBinding {
                binding: i as _,
                descriptor_type: binding.binding_type.into(),
                descriptor_count: binding.count,
                stage_flags: binding.shader_stage.into(),
                ..Default::default()
            })
            .collect::<Vec<_>>();

        let mut layout_create_info = vk::DescriptorSetLayoutCreateInfo::default();
        let mut layout_binding_flags;
        let mut flags_create_info;

        if let Some(variable_binding) = layout_desc.variable_binding {
            bindings.push(vk::DescriptorSetLayoutBinding {
                binding: layout_desc.bindings.len() as _,
                descriptor_type: variable_binding.binding_type.into(),
                descriptor_count: variable_binding.count,
                stage_flags: variable_binding.shader_stage.into(),
                ..Default::default()
            });

            layout_binding_flags = layout_desc
                .bindings
                .iter()
                .map(|_| vk::DescriptorBindingFlags::empty())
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

            flags_create_info =
                vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&layout_binding_flags);
            layout_create_info = layout_create_info
                .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
                .push_next(&mut flags_create_info);
        }

        layout_create_info = layout_create_info.bindings(&bindings);
        let descriptor_set_layout = unsafe {
            self.device
                .device
                .create_descriptor_set_layout(&layout_create_info, None)?
        };

        // NEW: Store metadata in DashMap, return handle with embedded data
        let handle = types::Handle::new(descriptor_set_layout.as_raw());
        
        // Compute descriptor counts for each binding
        let descriptor_counts = bindings.iter().map(|binding| binding.descriptor_count).collect();
        let update_after_bind = layout_desc.variable_binding.is_some();
        
        self.device.resources.bind_group_layouts.insert(
            handle.data(),
            super::renderer::BindGroupLayoutMetadata {
                descriptor_counts,
                update_after_bind,
                debug_name: None, // TODO: Add debug_name field to types::BindGroupLayoutDesc
            }
        );

        Ok(handle)
    }

    fn create_bind_group(
        &self,
        bind_group_desc: &types::BindGroupDesc,
    ) -> Result<types::Handle<types::BindGroup>, Box<dyn Error>> {
        // Get bind group layout info from metadata
        let layout_metadata = self.device.resources.bind_group_layouts
            .get(&bind_group_desc.layout.data())
            .ok_or("Unable to find bind group layout")?;
        let descriptor_counts = layout_metadata.descriptor_counts.clone();
        let descriptor_set_layout: vk::DescriptorSetLayout = bind_group_desc.layout.into();
        let update_after_bind = layout_metadata.update_after_bind;

        if bind_group_desc.bindings.len() != descriptor_counts.len() {
            return Err("Bind group layout and bind group descriptor have different number of bindings".into());
        }

        let descriptor_pool_sizes = std::iter::zip(bind_group_desc.bindings.iter(), descriptor_counts.iter())
            .map(|(binding, descriptor_count)| vk::DescriptorPoolSize {
                ty: binding.get_type().into(),
                descriptor_count: *descriptor_count,
            })
            .collect::<Vec<_>>();

        let mut descriptor_pool_create_info = vk::DescriptorPoolCreateInfo::default()
            .pool_sizes(&descriptor_pool_sizes)
            .max_sets(1);

        if update_after_bind {
            descriptor_pool_create_info =
                descriptor_pool_create_info.flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND);
        }

        let descriptor_pool = unsafe {
            self.device
                .device
                .create_descriptor_pool(&descriptor_pool_create_info, None)?
        };

        let set_layouts = [descriptor_set_layout];
        let mut descriptor_set_allocate_info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(descriptor_pool)
            .set_layouts(&set_layouts);

        let mut variable_allocate_info;
        if update_after_bind {
            variable_allocate_info =
                vk::DescriptorSetVariableDescriptorCountAllocateInfo::default().descriptor_counts(&descriptor_counts);
            descriptor_set_allocate_info = descriptor_set_allocate_info.push_next(&mut variable_allocate_info);
        }

        let descriptor_set = unsafe {
            self.device
                .device
                .allocate_descriptor_sets(&descriptor_set_allocate_info)?[0]
        };

        // Write descriptor sets to bind the actual resources
        let mut buffer_infos = Vec::new();
        let mut image_infos = Vec::new();

        // Collect all buffer and image infos using direct handle access
        for binding in bind_group_desc.bindings.iter() {
            match binding {
                types::Binding::StorageBuffer(buffer_handle)
                | types::Binding::UniformBuffer(buffer_handle)
                | types::Binding::UniformTexelBuffer(buffer_handle)
                | types::Binding::StorageTexelBuffer(buffer_handle) => {
                    let vk_buffer: vk::Buffer = (*buffer_handle).into();

                    buffer_infos.push(vk::DescriptorBufferInfo {
                        buffer: vk_buffer,
                        offset: 0,
                        range: vk::WHOLE_SIZE,
                    });
                },
                types::Binding::Sampler(texture_handle)
                | types::Binding::CombinedImageSampler(texture_handle)
                | types::Binding::SampledImage(texture_handle)
                | types::Binding::StorageImage(texture_handle)
                | types::Binding::InputAttachment(texture_handle) => {

                    // Convert handle to Vulkan objects
                    let image_view: vk::ImageView = (*texture_handle).into();
                    let sampler = if matches!(binding, types::Binding::Sampler(_) | types::Binding::CombinedImageSampler(_)) {
                        // Look up sampler from texture metadata
                        self.device.resources.textures
                            .get(&texture_handle.data()[0])
                            .and_then(|meta| meta.sampler)
                            .unwrap_or(vk::Sampler::null())
                    } else {
                        vk::Sampler::null()
                    };

                    image_infos.push(vk::DescriptorImageInfo {
                        sampler,
                        image_view: match binding {
                            types::Binding::Sampler(_) => vk::ImageView::null(),
                            _ => image_view,
                        },
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, // Default for most cases
                    });
                },
            }
        }

        // Then create write descriptor sets - use iterators to track indices naturally
        let mut buffer_iter = buffer_infos.iter();
        let mut image_iter = image_infos.iter();

        let write_descriptor_sets: Vec<_> = bind_group_desc
            .bindings
            .iter()
            .enumerate()
            .map(|(binding_index, binding)| {
                let descriptor_type = binding.get_type().into();
                let write_set = vk::WriteDescriptorSet::default()
                    .dst_set(descriptor_set)
                    .dst_binding(binding_index as u32)
                    .descriptor_type(descriptor_type);

                match binding {
                    // Buffer-based bindings
                    types::Binding::StorageBuffer(_)
                    | types::Binding::UniformBuffer(_)
                    | types::Binding::UniformTexelBuffer(_)
                    | types::Binding::StorageTexelBuffer(_) => {
                        let buffer_info = buffer_iter.next().expect("Buffer info should be available");
                        write_set.buffer_info(std::slice::from_ref(buffer_info))
                    },
                    // Image-based bindings
                    types::Binding::Sampler(_)
                    | types::Binding::CombinedImageSampler(_)
                    | types::Binding::SampledImage(_)
                    | types::Binding::StorageImage(_)
                    | types::Binding::InputAttachment(_) => {
                        let image_info = image_iter.next().expect("Image info should be available");
                        write_set.image_info(std::slice::from_ref(image_info))
                    },
                }
            })
            .collect();

        unsafe {
            self.device.device.update_descriptor_sets(&write_descriptor_sets, &[]);
        }

        // Create handle with descriptor_set as primary, pool as secondary
        let handle = types::Handle::new([descriptor_set.as_raw(), descriptor_pool.as_raw()]);
        self.device.resources.bind_groups.insert(
            (handle.data() as [u64; 2])[0], // Use primary handle (descriptor_set) as key
            super::renderer::BindGroupMetadata {
                debug_name: None, // TODO: Add debug_name field to BindGroupDesc
            }
        );
        
        Ok(handle)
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
                graphics_state,
            } => self.create_graphics_pipeline(vertex_shader, fragment_shader, bind_groups, graphics_state),
            types::ShaderDesc::Compute {
                debug_name: _,
                compute_shader,
                bind_groups,
            } => self.create_compute_pipeline(compute_shader, bind_groups),
            types::ShaderDesc::Mesh {
                debug_name: _,
                task_shader,
                mesh_shader,
                fragment_shader,
                bind_groups,
                graphics_state,
            } => self.create_mesh_pipeline(
                task_shader.as_ref(),
                mesh_shader,
                fragment_shader,
                bind_groups,
                graphics_state,
            ),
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

        let buffer = unsafe { self.device.device.create_buffer(&buffer_create_info, None)? };

        let mut allocator = self.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: &buffer_desc.debug_name.clone().unwrap_or("Unnamed Buffer".into()),
            location: buffer_desc.location.into(),
            layout: allocate::MemoryLayout::Linear,
            scheme: allocate::AllocationScheme::ManagedBuffer(buffer),
        })?;

        unsafe {
            self.device.device.bind_buffer_memory(
                buffer,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        let size = allocation.size() as u64;
        
        // NEW: Store metadata in DashMap, return handle with embedded data
        let handle = types::Handle::new(buffer.as_raw());
        self.device.resources.buffers.insert(
            handle.data(),
            super::renderer::BufferMetadata {
                allocation: Some(allocation),
                size,
                debug_name: buffer_desc.debug_name.clone(),
            }
        );

        Ok(handle)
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
            .array_layers(1)  // Standard for 2D textures
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(texture_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let image = unsafe { self.device.device.create_image(&image_create_info, None)? };

        let mut allocator = self.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: &texture_desc.debug_name.clone().unwrap_or("Unnamed Texture".into()),
            location: allocate::MemoryLocation::GpuOnly,
            layout: allocate::MemoryLayout::Tiled,
            scheme: allocate::AllocationScheme::ManagedImage(image),
        })?;

        unsafe {
            self.device
                .device
                .bind_image_memory(image, allocation.memory().device_memory, allocation.offset() as _)?
        };

        let image_view_create_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(view_type)
            .format(texture_desc.format.into())
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: texture_desc.format.aspects().into(),
                base_mip_level: 0,
                level_count: texture_desc.mip_levels,
                base_array_layer: 0,
                layer_count: 1,
            });

        let image_view = unsafe { self.device.device.create_image_view(&image_view_create_info, None)? };

        let sampler = texture_desc
            .sampler
            .as_ref()
            .map(|sampler_desc| {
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

                unsafe { self.device.device.create_sampler(&sampler_create_info, None) }
            })
            .transpose()?;

        // NEW: Create handle with image_view as primary, image as secondary
        let handle = types::Handle::new([image_view.as_raw(), image.as_raw()]);
        
        // Store metadata (including sampler) in DashMap
        self.device.resources.textures.insert(
            (handle.data() as [u64; 2])[0], // Use primary handle (image_view) as key
            super::renderer::TextureMetadata {
                allocation: Some(allocation),
                format: texture_desc.format.into(),
                sampler,
                debug_name: texture_desc.debug_name.clone(),
                swapchain_image: false,
            }
        );

        Ok(handle)
    }

    fn create_semaphore(
        &mut self,
        semaphore_desc: &types::SemaphoreDesc,
    ) -> Result<types::Handle<types::Semaphore>, Box<dyn Error>> {
        let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(semaphore_desc.initial_value);

        let semaphore_info = vk::SemaphoreCreateInfo::default().push_next(&mut timeline_info);
        let semaphore = unsafe { self.device.device.create_semaphore(&semaphore_info, None)? };

        // NEW: Store metadata in DashMap, return handle with embedded data
        let handle = types::Handle::new(semaphore.as_raw());
        self.device.resources.semaphores.insert(
            handle.data(),
            super::renderer::SemaphoreMetadata {
                debug_name: semaphore_desc.debug_name.clone(),
            }
        );
        
        Ok(handle)
    }

    fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice: &[T],
    ) -> Result<(), Box<dyn Error>> {
        // Get buffer metadata for allocation access
        let buffer_metadata = self.device.resources.buffers.get(&buffer.data())
            .ok_or("Unable to find buffer for upload")?;

        if let Some(mut slab) = buffer_metadata.allocation.as_ref().and_then(|alloc| alloc.mapped_slab()) {
            presser::copy_from_slice_to_offset(slice, &mut slab, 0)?;
        } else {
            return Err("Buffer is not mappable".into());
        }

        Ok(())
    }

    fn capabilities(&self) -> &types::DeviceCapabilities {
        &self.device.capabilities
    }
}

impl VulkanResourceManager {

    /// AIDEV-NOTE: Helper method to prepare bind group layouts for pipeline creation.
    /// Returns descriptor_set_layouts using direct handle conversion.
    #[inline]
    fn prepare_bind_group_layouts(
        &self,
        bind_groups: &[types::Handle<types::BindGroupLayout>],
    ) -> Result<Vec<vk::DescriptorSetLayout>, Box<dyn Error>> {
        let descriptor_set_layouts = bind_groups
            .iter()
            .map(|layout| (*layout).into())
            .collect::<Vec<vk::DescriptorSetLayout>>();

        Ok(descriptor_set_layouts)
    }

    /// AIDEV-NOTE: Helper method to create shader module from ShaderEntry.
    /// Handles SPIR-V reading and module creation pattern used across all pipeline types.
    #[inline]
    fn create_shader_module_from_entry(
        &self,
        shader_entry: &types::ShaderEntry,
    ) -> Result<(vk::ShaderModule, CString), Box<dyn Error>> {
        let mut spv = Cursor::new(&shader_entry.byte_code);
        let code = read_spv(&mut spv)?;
        let shader_info = vk::ShaderModuleCreateInfo::default().code(&code);

        let shader_module = unsafe { self.device.device.create_shader_module(&shader_info, None)? };

        let entry_name = CString::new(shader_entry.entry_point.clone())?;

        Ok((shader_module, entry_name))
    }

    /// AIDEV-NOTE: Helper method to create pipeline layout from descriptor set layouts.
    /// Eliminates 6-line duplication across all three pipeline creation functions.
    #[inline]
    fn create_pipeline_layout(
        &self,
        descriptor_set_layouts: &[vk::DescriptorSetLayout],
    ) -> Result<vk::PipelineLayout, Box<dyn Error>> {
        let layout_create_info = vk::PipelineLayoutCreateInfo::default().set_layouts(descriptor_set_layouts);

        let pipeline_layout = unsafe { self.device.device.create_pipeline_layout(&layout_create_info, None)? };

        Ok(pipeline_layout)
    }

    #[allow(dead_code)]
    fn create_graphics_pipeline(
        &mut self,
        vertex_shader: &types::ShaderEntry,
        fragment_shader: &types::ShaderEntry,
        bind_groups: &Vec<types::Handle<types::BindGroupLayout>>,
        graphics_state: &types::GraphicsStateDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        // Use helper methods to reduce duplication
        let descriptor_set_layouts = self.prepare_bind_group_layouts(bind_groups)?;
        let (vertex_shader_module, vertex_entry_name) = self.create_shader_module_from_entry(vertex_shader)?;
        let (fragment_shader_module, fragment_entry_name) = self.create_shader_module_from_entry(fragment_shader)?;
        let pipeline_layout = self.create_pipeline_layout(&descriptor_set_layouts)?;

        // Build shader stage create infos (graphics-specific)
        let shader_stage_create_infos = [
            vk::PipelineShaderStageCreateInfo {
                module: vertex_shader_module,
                p_name: vertex_entry_name.as_ptr(),
                stage: vk::ShaderStageFlags::VERTEX,
                ..Default::default()
            },
            vk::PipelineShaderStageCreateInfo {
                module: fragment_shader_module,
                p_name: fragment_entry_name.as_ptr(),
                stage: vk::ShaderStageFlags::FRAGMENT,
                ..Default::default()
            },
        ];

        // Configure vertex input (graphics-specific)
        let mut vertex_input_binding_descriptions = Vec::new();
        let mut vertex_input_attribute_descriptions = Vec::new();

        for (i, buffer_binding) in graphics_state.buffer_bindings.iter().enumerate() {
            vertex_input_binding_descriptions.push(vk::VertexInputBindingDescription {
                binding: i as u32,
                stride: buffer_binding.stride,
                input_rate: buffer_binding.input_rate.into(),
            });

            for (j, attribute) in buffer_binding.attributes.iter().enumerate() {
                vertex_input_attribute_descriptions.push(vk::VertexInputAttributeDescription {
                    location: j as u32,
                    binding: i as u32,
                    format: attribute.format.into(),
                    offset: attribute.offset,
                });
            }
        }

        let vertex_input_state_info = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_attribute_descriptions(&vertex_input_attribute_descriptions)
            .vertex_binding_descriptions(&vertex_input_binding_descriptions);

        let vertex_input_assembly_state_info =
            vk::PipelineInputAssemblyStateCreateInfo::default().topology(graphics_state.primitive_topology.into());

        // Configure rasterization state (graphics-specific configuration)
        let mut rasterization_info = vk::PipelineRasterizationStateCreateInfo::default()
            .front_face(graphics_state.front_face.into())
            .line_width(graphics_state.line_width)
            .polygon_mode(graphics_state.polygon_mode.into());

        if graphics_state.enable_cull {
            rasterization_info = rasterization_info.cull_mode(vk::CullModeFlags::BACK);
        }

        let multisample_state_info =
            vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);

        let mut depth_state_info = vk::PipelineDepthStencilStateCreateInfo::default();

        if let Some(depth_test) = graphics_state.depth_test.as_ref() {
            rasterization_info = rasterization_info.depth_clamp_enable(depth_test.clamp);
            if let Some(depth_bias) = depth_test.bias {
                rasterization_info = rasterization_info
                    .depth_bias_enable(true)
                    .depth_bias_constant_factor(depth_bias.constant_factor)
                    .depth_bias_clamp(depth_bias.clamp)
                    .depth_bias_slope_factor(depth_bias.slope_factor);
            }

            depth_state_info = depth_state_info
                .depth_test_enable(true)
                .depth_write_enable(depth_test.write)
                .depth_compare_op(depth_test.compare.into());

            if let Some(bounds) = depth_test.bounds {
                depth_state_info = depth_state_info
                    .depth_bounds_test_enable(true)
                    .min_depth_bounds(bounds.min)
                    .max_depth_bounds(bounds.max);
            }
        } else {
            depth_state_info = depth_state_info.depth_test_enable(false).depth_write_enable(false);
        }

        if let Some(stencil_test) = graphics_state.stencil_test.as_ref() {
            depth_state_info = depth_state_info
                .stencil_test_enable(true)
                .front(stencil_test.front.clone().into())
                .back(stencil_test.back.clone().into());
        } else {
            let noop_stencil_state = vk::StencilOpState::default()
                .fail_op(vk::StencilOp::KEEP)
                .pass_op(vk::StencilOp::KEEP)
                .depth_fail_op(vk::StencilOp::KEEP)
                .compare_op(vk::CompareOp::ALWAYS);

            depth_state_info = depth_state_info
                .stencil_test_enable(false)
                .front(noop_stencil_state)
                .back(noop_stencil_state);
        }

        let (mut color_blend_state, attachments) = match &graphics_state.blend_state {
            None => {
                let blend_attachments = graphics_state
                    .color_formats
                    .iter()
                    .map(|_| vk::PipelineColorBlendAttachmentState {
                        blend_enable: 0,
                        src_color_blend_factor: vk::BlendFactor::ONE,
                        dst_color_blend_factor: vk::BlendFactor::ZERO,
                        color_blend_op: vk::BlendOp::ADD,
                        src_alpha_blend_factor: vk::BlendFactor::ONE,
                        dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                        alpha_blend_op: vk::BlendOp::ADD,
                        color_write_mask: vk::ColorComponentFlags::RGBA,
                    })
                    .collect::<Vec<_>>();
                (vk::PipelineColorBlendStateCreateInfo::default(), blend_attachments)
            },
            Some(types::BlendState {
                attachments,
                constant_color,
            }) => {
                let blend_attachments = attachments
                    .iter()
                    .map(|attachment| match attachment {
                        None => vk::PipelineColorBlendAttachmentState {
                            blend_enable: 0,
                            ..Default::default()
                        },
                        Some(attachment) => vk::PipelineColorBlendAttachmentState {
                            blend_enable: 1,
                            src_color_blend_factor: attachment.src_color_factor.into(),
                            dst_color_blend_factor: attachment.dst_color_factor.into(),
                            color_blend_op: attachment.color_op.into(),
                            src_alpha_blend_factor: attachment.src_alpha_factor.into(),
                            dst_alpha_blend_factor: attachment.dst_alpha_factor.into(),
                            alpha_blend_op: attachment.alpha_op.into(),
                            color_write_mask: vk::ColorComponentFlags::RGBA,
                        },
                    })
                    .collect::<Vec<_>>();

                let mut color_blend_state = vk::PipelineColorBlendStateCreateInfo::default();
                if let Some(constant_color) = constant_color {
                    color_blend_state = color_blend_state.blend_constants([
                        constant_color.r,
                        constant_color.g,
                        constant_color.b,
                        constant_color.a,
                    ]);
                }

                (color_blend_state, blend_attachments)
            },
        };

        if attachments.len() > 0 {
            color_blend_state = color_blend_state.attachments(&attachments);
        }

        // Viewport and Scissor are set dynamically
        let dynamic_state = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let viewport_state_info = vk::PipelineViewportStateCreateInfo::default()
            .scissor_count(1)
            .viewport_count(1);
        let dynamic_state_info = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_state);

        let color_attachment_formats = graphics_state
            .color_formats
            .iter()
            .map(|&format| format.into())
            .collect::<Vec<_>>();

        let mut rendering_create_info =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&color_attachment_formats);

        if let Some(depth_stencil_format) = graphics_state.depth_stencil_format {
            rendering_create_info = rendering_create_info
                .depth_attachment_format(depth_stencil_format.into());
            
            // Only set stencil attachment format if the format actually has stencil components
            if depth_stencil_format.has_stencil() {
                rendering_create_info = rendering_create_info
                    .stencil_attachment_format(depth_stencil_format.into());
            }
        }

        let graphic_pipeline_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&shader_stage_create_infos)
            .vertex_input_state(&vertex_input_state_info)
            .input_assembly_state(&vertex_input_assembly_state_info)
            .viewport_state(&viewport_state_info)
            .rasterization_state(&rasterization_info)
            .multisample_state(&multisample_state_info)
            .depth_stencil_state(&depth_state_info)
            .color_blend_state(&color_blend_state)
            .dynamic_state(&dynamic_state_info)
            .layout(pipeline_layout)
            .push_next(&mut rendering_create_info);

        let graphics_pipelines = unsafe {
            self.device
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[graphic_pipeline_info], None)
                .expect("Unable to create graphics pipeline")
        };

        // No longer need to drop resources guard since we don't use locks

        let graphic_pipeline = graphics_pipelines[0];
        
        // Create handle with pipeline as primary, pipeline_layout as secondary
        let handle = types::Handle::new([graphic_pipeline.as_raw(), pipeline_layout.as_raw()]);
        self.device.resources.shaders.insert(
            (handle.data() as [u64; 2])[0], // Use primary handle (pipeline) as key
            super::renderer::ShaderMetadata {
                shader_modules: vec![vertex_shader_module, fragment_shader_module],
                debug_name: Some(format!("Graphics Pipeline: {} + {}", vertex_shader.entry_point, fragment_shader.entry_point)),
            }
        );

        Ok(handle)
    }

    fn create_compute_pipeline(
        &mut self,
        compute_shader: &types::ShaderEntry,
        bind_groups: &Vec<types::Handle<types::BindGroupLayout>>,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        // Use helper methods to reduce duplication
        let descriptor_set_layouts = self.prepare_bind_group_layouts(bind_groups)?;
        let (compute_shader_module, compute_entry_name) = self.create_shader_module_from_entry(compute_shader)?;
        let pipeline_layout = self.create_pipeline_layout(&descriptor_set_layouts)?;

        // AIDEV-NOTE: Compute pipeline creation is simpler than graphics pipeline
        // but follows the same helper pattern for consistency
        let shader_stage_create_info = vk::PipelineShaderStageCreateInfo {
            module: compute_shader_module,
            p_name: compute_entry_name.as_ptr(),
            stage: vk::ShaderStageFlags::COMPUTE,
            ..Default::default()
        };

        let compute_pipeline_create_info = vk::ComputePipelineCreateInfo::default()
            .stage(shader_stage_create_info)
            .layout(pipeline_layout);

        let compute_pipelines = unsafe {
            self.device
                .device
                .create_compute_pipelines(vk::PipelineCache::null(), &[compute_pipeline_create_info], None)
                .map_err(|e| format!("Unable to create compute pipeline: {:?}", e))?
        };

        // No longer need to drop resources guard since we don't use locks

        let compute_pipeline = compute_pipelines[0];
        
        // Create handle with pipeline as primary, pipeline_layout as secondary
        let handle = types::Handle::new([compute_pipeline.as_raw(), pipeline_layout.as_raw()]);
        self.device.resources.shaders.insert(
            (handle.data() as [u64; 2])[0], // Use primary handle (pipeline) as key
            super::renderer::ShaderMetadata {
                shader_modules: vec![compute_shader_module],
                debug_name: None, // TODO: Add debug name parameter to compute pipeline
            }
        );

        Ok(handle)
    }

    fn create_mesh_pipeline(
        &mut self,
        task_shader: Option<&types::ShaderEntry>,
        mesh_shader: &types::ShaderEntry,
        fragment_shader: &types::ShaderEntry,
        bind_groups: &Vec<types::Handle<types::BindGroupLayout>>,
        graphics_state: &types::GraphicsStateDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        // Use helper methods to reduce duplication
        let descriptor_set_layouts = self.prepare_bind_group_layouts(bind_groups)?;
        let (mesh_shader_module, mesh_entry_name) = self.create_shader_module_from_entry(mesh_shader)?;
        let (fragment_shader_module, fragment_entry_name) = self.create_shader_module_from_entry(fragment_shader)?;
        let pipeline_layout = self.create_pipeline_layout(&descriptor_set_layouts)?;

        // Build shader stage create infos (mesh-specific: task/mesh/fragment)
        let mut shader_stage_create_infos = Vec::new();
        let mut shader_modules = vec![mesh_shader_module, fragment_shader_module];

        // Add task shader if provided (mesh-specific)
        if let Some(task_shader) = task_shader {
            let (task_shader_module, task_entry_name) = self.create_shader_module_from_entry(task_shader)?;

            shader_stage_create_infos.push(vk::PipelineShaderStageCreateInfo {
                module: task_shader_module,
                p_name: task_entry_name.as_ptr(),
                stage: vk::ShaderStageFlags::TASK_EXT,
                ..Default::default()
            });

            shader_modules.push(task_shader_module);
        }

        // Add mesh shader stage
        shader_stage_create_infos.push(vk::PipelineShaderStageCreateInfo {
            module: mesh_shader_module,
            p_name: mesh_entry_name.as_ptr(),
            stage: vk::ShaderStageFlags::MESH_EXT,
            ..Default::default()
        });

        // Add fragment shader stage
        shader_stage_create_infos.push(vk::PipelineShaderStageCreateInfo {
            module: fragment_shader_module,
            p_name: fragment_entry_name.as_ptr(),
            stage: vk::ShaderStageFlags::FRAGMENT,
            ..Default::default()
        });

        // Mesh shaders don't use vertex input - they generate vertices themselves
        let vertex_input_state_info = vk::PipelineVertexInputStateCreateInfo::default();

        // Input assembly is not used for mesh shaders, but we still need to provide it
        let vertex_input_assembly_state_info =
            vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);

        // Configure rasterization state (same as graphics pipeline)
        let mut rasterization_info = vk::PipelineRasterizationStateCreateInfo::default()
            .front_face(graphics_state.front_face.into())
            .line_width(graphics_state.line_width)
            .polygon_mode(graphics_state.polygon_mode.into());

        if graphics_state.enable_cull {
            rasterization_info = rasterization_info.cull_mode(vk::CullModeFlags::BACK);
        }

        let multisample_state_info =
            vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);

        // Configure depth state
        let mut depth_state_info = vk::PipelineDepthStencilStateCreateInfo::default();

        if let Some(depth_test) = graphics_state.depth_test.as_ref() {
            rasterization_info = rasterization_info.depth_clamp_enable(depth_test.clamp);
            if let Some(depth_bias) = depth_test.bias {
                rasterization_info = rasterization_info
                    .depth_bias_enable(true)
                    .depth_bias_constant_factor(depth_bias.constant_factor)
                    .depth_bias_clamp(depth_bias.clamp)
                    .depth_bias_slope_factor(depth_bias.slope_factor);
            }

            depth_state_info = depth_state_info
                .depth_test_enable(true)
                .depth_write_enable(depth_test.write)
                .depth_compare_op(depth_test.compare.into());

            if let Some(bounds) = depth_test.bounds {
                depth_state_info = depth_state_info
                    .depth_bounds_test_enable(true)
                    .min_depth_bounds(bounds.min)
                    .max_depth_bounds(bounds.max);
            }
        } else {
            depth_state_info = depth_state_info.depth_test_enable(false).depth_write_enable(false);
        }

        // Configure stencil state
        if let Some(stencil_test) = graphics_state.stencil_test.as_ref() {
            depth_state_info = depth_state_info
                .stencil_test_enable(true)
                .front(stencil_test.front.clone().into())
                .back(stencil_test.back.clone().into());
        } else {
            let noop_stencil_state = vk::StencilOpState::default()
                .fail_op(vk::StencilOp::KEEP)
                .pass_op(vk::StencilOp::KEEP)
                .depth_fail_op(vk::StencilOp::KEEP)
                .compare_op(vk::CompareOp::ALWAYS);

            depth_state_info = depth_state_info
                .stencil_test_enable(false)
                .front(noop_stencil_state)
                .back(noop_stencil_state);
        }

        // Configure color blending
        let blend_attachments: Vec<_> = match &graphics_state.blend_state {
            None => graphics_state
                .color_formats
                .iter()
                .map(|_| vk::PipelineColorBlendAttachmentState {
                    blend_enable: 0,
                    src_color_blend_factor: vk::BlendFactor::ONE,
                    dst_color_blend_factor: vk::BlendFactor::ZERO,
                    color_blend_op: vk::BlendOp::ADD,
                    src_alpha_blend_factor: vk::BlendFactor::ONE,
                    dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                    alpha_blend_op: vk::BlendOp::ADD,
                    color_write_mask: vk::ColorComponentFlags::RGBA,
                })
                .collect(),
            Some(blend_state) => {
                graphics_state
                    .color_formats
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        if let Some(Some(attachment)) = blend_state.attachments.get(i) {
                            vk::PipelineColorBlendAttachmentState {
                                blend_enable: 1,
                                src_color_blend_factor: attachment.src_color_factor.into(),
                                dst_color_blend_factor: attachment.dst_color_factor.into(),
                                color_blend_op: attachment.color_op.into(),
                                src_alpha_blend_factor: attachment.src_alpha_factor.into(),
                                dst_alpha_blend_factor: attachment.dst_alpha_factor.into(),
                                alpha_blend_op: attachment.alpha_op.into(),
                                color_write_mask: vk::ColorComponentFlags::RGBA,
                            }
                        } else {
                            // Default no-blend state
                            vk::PipelineColorBlendAttachmentState {
                                blend_enable: 0,
                                src_color_blend_factor: vk::BlendFactor::ONE,
                                dst_color_blend_factor: vk::BlendFactor::ZERO,
                                color_blend_op: vk::BlendOp::ADD,
                                src_alpha_blend_factor: vk::BlendFactor::ONE,
                                dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                                alpha_blend_op: vk::BlendOp::ADD,
                                color_write_mask: vk::ColorComponentFlags::RGBA,
                            }
                        }
                    })
                    .collect()
            },
        };

        let color_blend_state = vk::PipelineColorBlendStateCreateInfo::default()
            .logic_op(vk::LogicOp::COPY)
            .attachments(&blend_attachments);

        // Configure viewport and dynamic state
        let viewports = [vk::Viewport::default()];
        let scissors = [vk::Rect2D::default()];
        let viewport_state_info = vk::PipelineViewportStateCreateInfo::default()
            .viewports(&viewports)
            .scissors(&scissors);

        let dynamic_state_info = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);

        // Configure rendering info for dynamic rendering
        let color_formats: Vec<vk::Format> = graphics_state
            .color_formats
            .iter()
            .map(|format| (*format).into())
            .collect();

        let mut rendering_create_info =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&color_formats);

        if let Some(depth_format) = graphics_state.depth_stencil_format {
            rendering_create_info = rendering_create_info.depth_attachment_format(depth_format.into());
        }

        // Create graphics pipeline for mesh shader
        let graphic_pipeline_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&shader_stage_create_infos)
            .vertex_input_state(&vertex_input_state_info)
            .input_assembly_state(&vertex_input_assembly_state_info)
            .viewport_state(&viewport_state_info)
            .rasterization_state(&rasterization_info)
            .multisample_state(&multisample_state_info)
            .depth_stencil_state(&depth_state_info)
            .color_blend_state(&color_blend_state)
            .dynamic_state(&dynamic_state_info)
            .layout(pipeline_layout)
            .push_next(&mut rendering_create_info);

        let graphics_pipelines = unsafe {
            self.device
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[graphic_pipeline_info], None)
                .map_err(|e| format!("Unable to create mesh shader pipeline: {:?}", e))?
        };

        // No longer need to drop resources guard since we don't use locks

        let graphic_pipeline = graphics_pipelines[0];
        
        // Create handle with pipeline as primary, pipeline_layout as secondary
        let handle = types::Handle::new([graphic_pipeline.as_raw(), pipeline_layout.as_raw()]);
        self.device.resources.shaders.insert(
            (handle.data() as [u64; 2])[0], // Use primary handle (pipeline) as key
            super::renderer::ShaderMetadata {
                shader_modules,
                debug_name: None, // TODO: Add debug name parameter to mesh pipeline
            }
        );

        Ok(handle)
    }
}

impl ResourceManagerShared {
    fn create_temp_buffer(
        &mut self,
        _bytes: u32,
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
        // Access texture metadata for any operations needed
        let _texture_metadata = self.dispatcher.device.resources.textures
            .get(&(upload_desc.texture.data() as [u64; 2])[0])
            .ok_or("Unable to find texture for upload")?;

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
