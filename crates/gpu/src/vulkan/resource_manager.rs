use ash::{util::read_spv, vk};
use slotmap::Key;
use std::{error::Error, ffi::CString, io::Cursor, sync::Arc};

use log::debug;

use crate::{allocate, gpu::ResourceManager, types};

use super::{
    VulkanApi,
    instance::DeviceShared,
    metadata::{BufferMetadata, SamplerMetadata, SemaphoreMetadata, ShaderMetadata, TextureMetadata},
};

/// Resource manager for creating and destroying GPU resources.
/// Accesses allocator and descriptors through the DeviceContext.
#[derive(Clone)]
pub struct VulkanResourceManager {
    pub(crate) device: Arc<DeviceShared>,
}

impl ResourceManager for VulkanResourceManager {
    type A = VulkanApi;

    fn create_shader(
        &mut self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        if shader_desc.pipeline_type == types::PipelineType::Compute {
            return self.create_compute_pipeline(shader_desc);
        }

        let graphics_state = shader_desc
            .graphics_state
            .as_ref()
            .ok_or("Graphics pipeline missing graphics state")?;

        let mut shader_modules = Vec::new();
        let mut entry_point_names = Vec::new();
        let shader_stage_create_infos = shader_desc
            .stages
            .iter()
            .map(|entry| {
                let mut spv = Cursor::new(&entry.byte_code);
                let code = read_spv(&mut spv)?;
                let shader_info = vk::ShaderModuleCreateInfo::default().code(&code);
                let entry_point_name = CString::new(entry.entry_point.clone())?;
                let name_pointer = entry_point_name.as_ptr();
                let shader_module = unsafe { self.device.handles.device.create_shader_module(&shader_info, None)? };

                shader_modules.push(shader_module);
                entry_point_names.push(entry_point_name);
                Ok(vk::PipelineShaderStageCreateInfo {
                    module: shader_module,
                    p_name: name_pointer,
                    stage: entry.stage.into(),
                    ..Default::default()
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        let vertex_input_state_info = vk::PipelineVertexInputStateCreateInfo::default();
        let vertex_input_assembly_state_info = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(graphics_state.primitive_topology.into())
            .primitive_restart_enable(false);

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
                .front(stencil_test.front.into())
                .back(stencil_test.back.into());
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

        if !attachments.is_empty() {
            color_blend_state = color_blend_state.attachments(&attachments);
        }

        // Configure viewport and dynamic state
        let viewports = [vk::Viewport::default()];
        let scissors = [vk::Rect2D::default()];
        let viewport_state_info = vk::PipelineViewportStateCreateInfo::default()
            .viewports(&viewports)
            .scissors(&scissors);

        let dynamic_state_info = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);

        let color_attachment_formats = graphics_state
            .color_formats
            .iter()
            .map(|format| (*format).into())
            .collect::<Vec<_>>();

        let mut rendering_create_info =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&color_attachment_formats);

        if let Some(depth_stencil_format) = graphics_state.depth_stencil_format {
            rendering_create_info = rendering_create_info.depth_attachment_format(depth_stencil_format.into());

            // Only set stencil attachment format if the format actually has stencil components
            if depth_stencil_format.has_stencil() {
                rendering_create_info = rendering_create_info.stencil_attachment_format(depth_stencil_format.into());
            }
        }

        let graphic_pipeline_info = vk::GraphicsPipelineCreateInfo::default()
            .flags(vk::PipelineCreateFlags::DESCRIPTOR_BUFFER_EXT)
            .stages(&shader_stage_create_infos)
            .vertex_input_state(&vertex_input_state_info)
            .input_assembly_state(&vertex_input_assembly_state_info)
            .viewport_state(&viewport_state_info)
            .rasterization_state(&rasterization_info)
            .multisample_state(&multisample_state_info)
            .depth_stencil_state(&depth_state_info)
            .color_blend_state(&color_blend_state)
            .dynamic_state(&dynamic_state_info)
            .layout(self.device.handles.pipeline_layout)
            .push_next(&mut rendering_create_info);

        let graphics_pipelines = unsafe {
            self.device
                .handles
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[graphic_pipeline_info], None)
                .expect("Unable to create graphics pipeline")
        };

        let graphics_pipeline = graphics_pipelines[0];
        let mut resources = self.device.resources.write().unwrap();
        let key = resources.shaders.insert(ShaderMetadata {
            pipeline: graphics_pipeline,
            shader_modules,
            _debug_name: Some("Pipeline".into()),
        });

        Ok(types::Handle::new(key))
    }

    fn destroy_shader(
        &mut self,
        shader: types::Handle<types::Shader>,
    ) -> Result<(), Box<dyn Error>> {
        let mut resources = self.device.resources.write().unwrap();
        let shader_metadata = resources
            .shaders
            .remove(shader.data())
            .ok_or("Unable to find shader for destruction")?;

        unsafe {
            self.device
                .handles
                .device
                .destroy_pipeline(shader_metadata.pipeline, None);
            for module in shader_metadata.shader_modules {
                self.device.handles.device.destroy_shader_module(module, None);
            }
        }

        Ok(())
    }

    fn create_sampler(
        &mut self,
        sampler_desc: &types::SamplerDesc,
    ) -> Result<types::Handle<types::Sampler>, Box<dyn Error>> {
        let create_info = vk::SamplerCreateInfo::default()
            .mag_filter(sampler_desc.mag_filter.into())
            .min_filter(sampler_desc.min_filter.into())
            .mipmap_mode(sampler_desc.mipmap_mode.into())
            .address_mode_u(sampler_desc.wrap_mode.into())
            .address_mode_v(sampler_desc.wrap_mode.into())
            .address_mode_w(sampler_desc.wrap_mode.into())
            .anisotropy_enable(sampler_desc.anisotropy.is_some())
            .max_anisotropy(sampler_desc.anisotropy.unwrap_or(1.0))
            .compare_enable(sampler_desc.compare_op.is_some())
            .compare_op(sampler_desc.compare_op.map(Into::into).unwrap_or(vk::CompareOp::ALWAYS))
            .min_lod(sampler_desc.lod_clamp.as_ref().map_or(0.0, |r| r.start))
            .max_lod(sampler_desc.lod_clamp.as_ref().map_or(vk::LOD_CLAMP_NONE, |r| r.end))
            .mip_lod_bias(sampler_desc.lod_bias.unwrap_or(0.0))
            .border_color(sampler_desc.border_color.into())
            .unnormalized_coordinates(false);

        let sampler = unsafe { self.device.handles.device.create_sampler(&create_info, None)? };

        let mut resources = self.device.resources.write().unwrap();
        let key = resources.samplers.insert(SamplerMetadata {
            sampler,
            _debug_name: sampler_desc.debug_name.clone(),
        });
        drop(resources);

        let index = key.data().as_ffi() as u32;
        let mut descriptors = self
            .device
            .descriptors
            .write()
            .map_err(|_| "Failed to lock descriptors for writing")?;
        descriptors.write_sampler(&self.device.handles.descriptor_buffer_ext, index, sampler);

        Ok(types::Handle::new(key))
    }

    fn destroy_sampler(
        &mut self,
        sampler: types::Handle<types::Sampler>,
    ) -> Result<(), Box<dyn Error>> {
        let mut resources = self.device.resources.write().unwrap();
        let sampler_metadata = resources
            .samplers
            .remove(sampler.data())
            .ok_or("Unable to find sampler for destruction")?;

        unsafe {
            self.device
                .handles
                .device
                .destroy_sampler(sampler_metadata.sampler, None);
        }

        Ok(())
    }

    fn sampler_bindless_index(
        &self,
        sampler: types::Handle<types::Sampler>,
    ) -> Result<u32, Box<dyn Error>> {
        Ok(sampler.data().data().as_ffi() as u32)
    }

    fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, Box<dyn Error>> {
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(buffer_desc.size as u64)
            .usage(buffer_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { self.device.handles.device.create_buffer(&buffer_create_info, None)? };

        let mut allocator = self.device.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: &buffer_desc.debug_name.clone().unwrap_or("Unnamed Buffer".into()),
            location: buffer_desc.location,
            layout: allocate::MemoryLayout::Linear,
            scheme: match buffer_desc.scheme {
                types::BufferScheme::Managed => allocate::AllocationScheme::ManagedBuffer(buffer),
                types::BufferScheme::Dedicated => allocate::AllocationScheme::DedicatedBuffer(buffer),
            },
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

        let mut resources = self.device.resources.write().unwrap();
        let key = resources.buffers.insert(BufferMetadata {
            buffer,
            allocation,
            device_address,
            _debug_name: buffer_desc.debug_name.clone(),
        });

        Ok(types::Handle::new(key))
    }

    fn destroy_buffer(
        &mut self,
        buffer: types::Handle<types::Buffer>,
    ) -> Result<(), Box<dyn Error>> {
        let mut resources = self.device.resources.write().unwrap();
        let buffer_metadata = resources
            .buffers
            .remove(buffer.data())
            .ok_or("Unable to find buffer for destruction")?;

        unsafe {
            self.device.handles.device.destroy_buffer(buffer_metadata.buffer, None);
        }

        // Free memory allocation
        let mut allocator = self.device.allocator.write().unwrap();
        allocator.free(buffer_metadata.allocation)?;

        Ok(())
    }

    fn buffer_gpu_ptr(
        &mut self,
        buffer: types::Handle<types::Buffer>,
    ) -> Result<u64, Box<dyn Error>> {
        let resource = self.device.resources.read().unwrap();
        let buffer_metadata = resource
            .buffers
            .get(buffer.data())
            .ok_or("Unable to find buffer for GPU pointer retrieval")?;

        Ok(buffer_metadata.device_address)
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

        let debug_name = texture_desc.debug_name.as_deref().unwrap_or("Unnamed Texture");

        let image = unsafe { self.device.handles.device.create_image(&image_create_info, None)? };
        debug!("create_texture '{}': vkCreateImage ok", debug_name);

        let mut allocator = self.device.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: &texture_desc.debug_name.clone().unwrap_or("Unnamed Texture".into()),
            location: allocate::MemoryLocation::GpuOnly,
            layout: allocate::MemoryLayout::Tiled,
            scheme: allocate::AllocationScheme::ManagedImage(image),
        })?;
        debug!("create_texture '{}': allocated {} bytes", debug_name, allocation.size());
        drop(allocator);

        unsafe {
            self.device.handles.device.bind_image_memory(
                image,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };
        debug!("create_texture '{}': bound image memory", debug_name);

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

        let image_view = unsafe {
            self.device
                .handles
                .device
                .create_image_view(&image_view_create_info, None)?
        };
        debug!("create_texture '{}': created image view", debug_name);

        // Allocate in registry, returning generational handle
        let mut resources = self.device.resources.write().unwrap();
        let key = resources.textures.insert(TextureMetadata {
            image,
            image_view,
            allocation: Some(allocation),
            format: texture_desc.format.into(),
            aspect_mask: texture_desc.format.aspects().into(),
            _debug_name: texture_desc.debug_name.clone(),
            swapchain_image: false,
        });
        debug!(
            "create_texture '{}': inserted into slotmap (index {})",
            debug_name,
            key.data().as_ffi() as u32
        );
        drop(resources);

        // Auto-register non-depth textures in the bindless descriptor buffer
        // Depth textures are not registered as they're typically used as attachments, not sampled
        if !texture_desc.format.has_depth() {
            // Get the index from the slotmap key (lower 32 bits of as_ffi())
            let index = key.data().as_ffi() as u32;
            let mut descriptors = self
                .device
                .descriptors
                .write()
                .map_err(|_| "Failed to lock descriptors for writing")?;
            descriptors.write_image(
                &self.device.handles.descriptor_buffer_ext,
                index,
                image_view,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            );
            debug!(
                "create_texture '{}': wrote bindless descriptor at index {}",
                debug_name, index
            );
        }

        Ok(types::Handle::new(key))
    }

    fn destroy_texture(
        &mut self,
        texture: types::Handle<types::Texture>,
    ) -> Result<(), Box<dyn Error>> {
        let mut resources = self.device.resources.write().unwrap();
        let texture_metadata = resources
            .textures
            .remove(texture.data())
            .ok_or("Unable to find texture for destruction")?;

        unsafe {
            self.device
                .handles
                .device
                .destroy_image_view(texture_metadata.image_view, None);
            self.device.handles.device.destroy_image(texture_metadata.image, None);
        }

        // Free memory allocation
        if let Some(allocation) = texture_metadata.allocation {
            let mut allocator = self.device.allocator.write().unwrap();
            allocator.free(allocation)?;
        }

        Ok(())
    }

    fn create_semaphore(
        &mut self,
        semaphore_desc: &types::SemaphoreDesc,
    ) -> Result<types::Handle<types::Semaphore>, Box<dyn Error>> {
        let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(semaphore_desc.initial_value);

        let semaphore_info = vk::SemaphoreCreateInfo::default().push_next(&mut timeline_info);
        let semaphore = unsafe { self.device.handles.device.create_semaphore(&semaphore_info, None)? };

        let mut resources = self.device.resources.write().unwrap();
        let key = resources.semaphores.insert(SemaphoreMetadata {
            semaphore,
            _debug_name: semaphore_desc.debug_name.clone(),
        });

        Ok(types::Handle::new(key))
    }

    fn destroy_semaphore(
        &mut self,
        semaphore: types::Handle<types::Semaphore>,
    ) -> Result<(), Box<dyn Error>> {
        let mut resources = self.device.resources.write().unwrap();
        let semaphore_metadata = resources
            .semaphores
            .remove(semaphore.data())
            .ok_or("Unable to find semaphore for destruction")?;

        unsafe {
            self.device
                .handles
                .device
                .destroy_semaphore(semaphore_metadata.semaphore, None);
        }

        Ok(())
    }

    fn copy_slice_to_buffer<'a, T: Copy>(
        &self,
        copy_desc: types::SliceToBufferCopyDesc<'a, T>,
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.device.resources.read().unwrap();
        if let Some(buffer_metadata) = resources.buffers.get(copy_desc.buffer.data()) {
            let result = buffer_metadata
                .allocation
                .mapped_slab()
                .map(|mut slab| presser::copy_from_slice_to_offset(copy_desc.slice, &mut slab, copy_desc.offset));

            match result {
                Some(Ok(_)) => Ok(()),
                Some(Err(_)) => Err("Buffer copy failed".into()),
                None => Err("Buffer is not mappable".into()),
            }
        } else {
            Err("Unable to find buffer for upload".into())
        }
    }

    fn capabilities(&self) -> &types::DeviceCapabilities {
        &self.device.capabilities
    }

    fn texture_bindless_index(
        &self,
        texture: types::Handle<types::Texture>,
    ) -> Result<u32, Box<dyn Error>> {
        // The bindless index is the slotmap key's index, which corresponds to
        // where the texture descriptor was written in the descriptor buffer.
        // KeyData::as_ffi() returns (version << 32) | idx, so we mask to get just the idx.
        Ok(texture.data().data().as_ffi() as u32)
    }
}

impl VulkanResourceManager {
    fn create_compute_pipeline(
        &mut self,
        pipeline_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        let compute_entry = pipeline_desc
            .stages
            .iter()
            .find(|stage| stage.stage == types::ShaderStage::Compute)
            .ok_or("Compute pipeline missing compute shader")?;

        let mut spv = Cursor::new(&compute_entry.byte_code);
        let code = read_spv(&mut spv)?;
        let shader_info = vk::ShaderModuleCreateInfo::default().code(&code);
        let entry_point_name = CString::new(compute_entry.entry_point.clone())?;
        let shader_module = unsafe { self.device.handles.device.create_shader_module(&shader_info, None)? };

        let shader_stage_create_info = vk::PipelineShaderStageCreateInfo {
            module: shader_module,
            p_name: entry_point_name.as_ptr(),
            stage: vk::ShaderStageFlags::COMPUTE,
            ..Default::default()
        };

        let compute_pipeline_create_info = vk::ComputePipelineCreateInfo::default()
            .flags(vk::PipelineCreateFlags::DESCRIPTOR_BUFFER_EXT)
            .stage(shader_stage_create_info)
            .layout(self.device.handles.pipeline_layout);

        let compute_pipelines = unsafe {
            self.device
                .handles
                .device
                .create_compute_pipelines(vk::PipelineCache::null(), &[compute_pipeline_create_info], None)
                .map_err(|e| format!("Unable to create compute pipeline: {:?}", e))?
        };

        let compute_pipeline = compute_pipelines[0];

        // Create handle with pipeline as primary, pipeline_layout as secondary
        let mut resources = self.device.resources.write().unwrap();
        let key = resources.shaders.insert(ShaderMetadata {
            pipeline: compute_pipeline,
            shader_modules: vec![shader_module],
            _debug_name: None, // TODO: Add debug name parameter to compute pipeline
        });

        Ok(types::Handle::new(key))
    }
}

/*
impl ResourceManagerShared {
    #[allow(dead_code)]
    fn _create_temp_buffer(
        &mut self,
        _bytes: u32,
    ) -> Result<temp_allocator::TempBuffer, Box<dyn Error>> {
        todo!()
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

                let allocation = self.device.allocator.allocate(allocate::AllocationCreateDesc {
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
    }
        */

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
            _debug_name: Some("Staging Buffer".into()),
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
}
    */
