use ash::{
    util::read_spv,
    vk::{self, TaggedStructure as _},
};
use slotmap::{DefaultKey, Key};
use std::{ffi::CString, io::Cursor, sync::Arc};

use log::debug;

use crate::{allocate, gpu::ResourceManager, types};

use super::{
    VulkanApi,
    instance::{DeferredResource, DeviceContext},
    metadata::{BufferMetadata, SamplerMetadata, SemaphoreMetadata, ShaderMetadata, TextureMetadata},
};

/// Resource manager for creating and destroying GPU resources.
/// Accesses allocator and descriptors through the DeviceContext.
#[derive(Clone)]
pub struct VulkanResourceManager {
    pub(crate) device: Arc<DeviceContext>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TextureBindlessRegistration {
    sampled_layout: Option<vk::ImageLayout>,
    storage_layout: Option<vk::ImageLayout>,
}

/// Returns the descriptor-buffer index for a slotmap resource key.
///
/// `slotmap::KeyData::as_ffi()` packs keys as `(version << 32) | idx`.
/// Bindless descriptor tables are indexed by the stable slot index only, so
/// this intentionally discards the generation. Deferred destruction prevents
/// in-flight slot reuse; any app-side stale cross-frame index is an app bug.
pub(crate) fn bindless_index(key: DefaultKey) -> u32 {
    key.data().as_ffi() as u32
}

fn texture_bindless_registration(usage: types::ImageUsage) -> TextureBindlessRegistration {
    let has_sampled = usage.contains(types::ImageUsage::Sampled);
    let has_storage = usage.contains(types::ImageUsage::Storage);

    TextureBindlessRegistration {
        sampled_layout: has_sampled.then_some(if has_storage {
            vk::ImageLayout::GENERAL
        } else {
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        }),
        storage_layout: has_storage.then_some(vk::ImageLayout::GENERAL),
    }
}

fn texture_image_types(texture_desc: &types::TextureDesc) -> (vk::ImageType, vk::ImageViewType) {
    assert!(
        texture_desc.dimensions.iter().all(|extent| *extent >= 1),
        "TextureDesc dimensions must be at least 1 in every axis"
    );

    match texture_desc.dimension {
        types::TextureDimension::D1 => {
            assert!(
                texture_desc.dimensions[1] == 1 && texture_desc.dimensions[2] == 1,
                "TextureDimension::D1 requires height == 1 and depth == 1"
            );
            (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D)
        },
        types::TextureDimension::D2 => {
            assert!(
                texture_desc.dimensions[2] == 1,
                "TextureDimension::D2 requires depth == 1"
            );
            (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D)
        },
        types::TextureDimension::D3 => (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D),
    }
}

impl ResourceManager for VulkanResourceManager {
    type A = VulkanApi;

    fn create_shader(
        &mut self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, types::ResourceError> {
        shader_desc.validate()?;

        if shader_desc.pipeline_type == types::PipelineType::Compute {
            return self.create_compute_pipeline(shader_desc);
        }

        let graphics_state = shader_desc
            .graphics_state
            .as_ref()
            .ok_or(types::ResourceError::MissingGraphicsState)?;

        let mut shader_modules = Vec::new();
        let mut entry_point_names = Vec::new();
        let shader_stage_create_infos = shader_desc
            .stages
            .iter()
            .map(|entry| {
                let mut spv = Cursor::new(&entry.byte_code);
                let code = read_spv(&mut spv)?;
                let shader_info = vk::ShaderModuleCreateInfo::default().code(&code);
                let entry_point_name = CString::new(entry.entry_point)?;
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
            .collect::<Result<Vec<_>, types::ResourceError>>()?;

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
            .push(&mut rendering_create_info);

        let graphics_pipelines = unsafe {
            self.device
                .handles
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[graphic_pipeline_info], None)
                .map_err(|(_, source)| types::ResourceError::ShaderCreation { source })?
        };

        let graphics_pipeline = graphics_pipelines[0];
        let mut resources = self.device.resources.write().unwrap();
        let key = resources.shaders.insert(Some(ShaderMetadata {
            pipeline: graphics_pipeline,
            shader_modules,
            _debug_name: shader_desc.debug_name.map(str::to_owned),
        }));

        Ok(types::Handle::new(key))
    }

    fn destroy_shader(
        &mut self,
        shader: types::Handle<types::Shader>,
    ) -> Result<(), types::ResourceError> {
        let mut resources = self.device.resources.write().unwrap();
        let shader_metadata = resources.shaders.get_mut(shader.data()).and_then(Option::take).ok_or(
            types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Shader,
            },
        )?;
        drop(resources);

        self.device
            .enqueue_destruction(Some(shader.data()), DeferredResource::Shader(shader_metadata));

        Ok(())
    }

    fn create_sampler(
        &mut self,
        sampler_desc: &types::SamplerDesc,
    ) -> Result<types::Handle<types::Sampler>, types::ResourceError> {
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
        let key = resources.samplers.insert(Some(SamplerMetadata {
            sampler,
            _debug_name: sampler_desc.debug_name.map(str::to_owned),
        }));
        drop(resources);

        let index = bindless_index(key);
        let mut descriptors = self
            .device
            .descriptors
            .write()
            .expect("descriptor lock poisoned while creating sampler");
        descriptors.write_sampler(&self.device.handles.descriptor_buffer_ext, index, sampler);

        Ok(types::Handle::new(key))
    }

    fn destroy_sampler(
        &mut self,
        sampler: types::Handle<types::Sampler>,
    ) -> Result<(), types::ResourceError> {
        let mut resources = self.device.resources.write().unwrap();
        let sampler_metadata = resources
            .samplers
            .get_mut(sampler.data())
            .and_then(Option::take)
            .ok_or(types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Sampler,
            })?;
        drop(resources);

        self.device
            .enqueue_destruction(Some(sampler.data()), DeferredResource::Sampler(sampler_metadata));

        Ok(())
    }

    fn sampler_bindless_index(
        &self,
        sampler: types::Handle<types::Sampler>,
    ) -> Result<u32, types::ResourceError> {
        let resources = self.device.resources.read().unwrap();
        resources
            .samplers
            .get(sampler.data())
            .and_then(Option::as_ref)
            .ok_or(types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Sampler,
            })?;

        Ok(bindless_index(sampler.data()))
    }

    fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, types::ResourceError> {
        let buffer_create_info = vk::BufferCreateInfo::default()
            .size(buffer_desc.size as u64)
            .usage(buffer_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { self.device.handles.device.create_buffer(&buffer_create_info, None)? };

        let mut allocator = self.device.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: buffer_desc.debug_name.unwrap_or("Unnamed Buffer"),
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
        let key = resources.buffers.insert(Some(BufferMetadata {
            buffer,
            allocation,
            device_address,
            _debug_name: buffer_desc.debug_name.map(str::to_owned),
        }));

        Ok(types::Handle::new(key))
    }

    fn destroy_buffer(
        &mut self,
        buffer: types::Handle<types::Buffer>,
    ) -> Result<(), types::ResourceError> {
        let mut resources = self.device.resources.write().unwrap();
        let buffer_metadata = resources.buffers.get_mut(buffer.data()).and_then(Option::take).ok_or(
            types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            },
        )?;
        drop(resources);

        self.device
            .enqueue_destruction(Some(buffer.data()), DeferredResource::Buffer(buffer_metadata));

        Ok(())
    }

    fn buffer_gpu_ptr(
        &self,
        buffer: types::Handle<types::Buffer>,
    ) -> Result<u64, types::ResourceError> {
        let resource = self.device.resources.read().unwrap();
        let buffer_metadata = resource.buffers.get(buffer.data()).and_then(Option::as_ref).ok_or(
            types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            },
        )?;

        Ok(buffer_metadata.device_address)
    }

    fn create_texture(
        &mut self,
        texture_desc: &types::TextureDesc,
    ) -> Result<types::Handle<types::Texture>, types::ResourceError> {
        let (image_type, view_type) = texture_image_types(texture_desc);

        let image_create_info = vk::ImageCreateInfo::default()
            .image_type(image_type)
            .format(texture_desc.format.into())
            .extent(vk::Extent3D {
                width:  texture_desc.dimensions[0],
                height: texture_desc.dimensions[1],
                depth:  texture_desc.dimensions[2],
            })
            .mip_levels(texture_desc.mip_levels)
            .array_layers(1)  // Single array layer (no texture arrays/cubemaps)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(texture_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let debug_name = texture_desc.debug_name.unwrap_or("Unnamed Texture");

        let image = unsafe { self.device.handles.device.create_image(&image_create_info, None)? };
        debug!("create_texture '{}': vkCreateImage ok", debug_name);

        let mut allocator = self.device.allocator.write().unwrap();
        let allocation = allocator.allocate(allocate::AllocationCreateDesc {
            name: texture_desc.debug_name.unwrap_or("Unnamed Texture"),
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

        let registration = texture_bindless_registration(texture_desc.usage);
        let bindless_registered = registration.sampled_layout.is_some() || registration.storage_layout.is_some();

        // Allocate in registry, returning generational handle
        let mut resources = self.device.resources.write().unwrap();
        let key = resources.textures.insert(Some(TextureMetadata {
            image,
            image_view,
            allocation: Some(allocation),
            format: texture_desc.format.into(),
            aspect_mask: texture_desc.format.aspects().into(),
            bindless_registered,
            _debug_name: texture_desc.debug_name.map(str::to_owned),
            swapchain_image: false,
        }));
        debug!(
            "create_texture '{}': inserted into slotmap (index {})",
            debug_name,
            bindless_index(key)
        );
        drop(resources);

        if bindless_registered {
            let index = bindless_index(key);
            let mut descriptors = self
                .device
                .descriptors
                .write()
                .expect("descriptor lock poisoned while creating texture");
            if let Some(layout) = registration.sampled_layout {
                descriptors.write_sampled_image(&self.device.handles.descriptor_buffer_ext, index, image_view, layout);
            }
            if let Some(layout) = registration.storage_layout {
                descriptors.write_storage_image(&self.device.handles.descriptor_buffer_ext, index, image_view, layout);
            }
            debug!(
                "create_texture '{}': wrote bindless descriptor(s) at index {}",
                debug_name, index
            );
        }

        Ok(types::Handle::new(key))
    }

    fn destroy_texture(
        &mut self,
        texture: types::Handle<types::Texture>,
    ) -> Result<(), types::ResourceError> {
        let mut resources = self.device.resources.write().unwrap();
        let texture_metadata = resources
            .textures
            .get_mut(texture.data())
            .and_then(Option::take)
            .ok_or(types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Texture,
            })?;
        drop(resources);

        self.device
            .enqueue_destruction(Some(texture.data()), DeferredResource::Texture(texture_metadata));

        Ok(())
    }

    fn create_semaphore(
        &mut self,
        semaphore_desc: &types::SemaphoreDesc,
    ) -> Result<types::Handle<types::Semaphore>, types::ResourceError> {
        let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(semaphore_desc.initial_value);

        let semaphore_info = vk::SemaphoreCreateInfo::default().push(&mut timeline_info);
        let semaphore = unsafe { self.device.handles.device.create_semaphore(&semaphore_info, None)? };

        let mut resources = self.device.resources.write().unwrap();
        let key = resources.semaphores.insert(Some(SemaphoreMetadata {
            semaphore,
            _debug_name: semaphore_desc.debug_name.map(str::to_owned),
        }));

        Ok(types::Handle::new(key))
    }

    fn destroy_semaphore(
        &mut self,
        semaphore: types::Handle<types::Semaphore>,
    ) -> Result<(), types::ResourceError> {
        let mut resources = self.device.resources.write().unwrap();
        let semaphore_metadata = resources
            .semaphores
            .get_mut(semaphore.data())
            .and_then(Option::take)
            .ok_or(types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Semaphore,
            })?;
        drop(resources);

        self.device
            .enqueue_destruction(Some(semaphore.data()), DeferredResource::Semaphore(semaphore_metadata));

        Ok(())
    }

    fn copy_slice_to_buffer<'a, T: Copy>(
        &self,
        copy_desc: types::SliceToBufferCopyDesc<'a, T>,
    ) -> Result<(), types::ResourceError> {
        let resources = self.device.resources.read().unwrap();
        if let Some(buffer_metadata) = resources.buffers.get(copy_desc.buffer.data()).and_then(Option::as_ref) {
            let result = buffer_metadata
                .allocation
                .mapped_slab()
                .map(|mut slab| presser::copy_from_slice_to_offset(copy_desc.slice, &mut slab, copy_desc.offset));

            match result {
                Some(Ok(_)) => Ok(()),
                Some(Err(_)) => Err(types::ResourceError::BufferCopyFailed),
                None => Err(types::ResourceError::BufferNotMappable),
            }
        } else {
            Err(types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Buffer,
            })
        }
    }

    fn capabilities(&self) -> &types::DeviceCapabilities {
        &self.device.capabilities
    }

    fn texture_bindless_index(
        &self,
        texture: types::Handle<types::Texture>,
    ) -> Result<u32, types::ResourceError> {
        let resources = self.device.resources.read().unwrap();
        let texture_metadata = resources.textures.get(texture.data()).and_then(Option::as_ref).ok_or(
            types::ResourceError::InvalidHandle {
                kind: types::ResourceKind::Texture,
            },
        )?;

        if !texture_metadata.bindless_registered {
            return Err(types::ResourceError::UnregisteredBindlessResource {
                kind: types::ResourceKind::Texture,
            });
        }

        Ok(bindless_index(texture.data()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d2_texture_dimension_uses_2d_image_and_view_for_single_row_texture() {
        let desc = types::TextureDesc {
            dimension: types::TextureDimension::D2,
            dimensions: [256, 1, 1],
            ..Default::default()
        };

        let (image_type, view_type) = texture_image_types(&desc);

        assert_eq!(image_type, vk::ImageType::TYPE_2D);
        assert_eq!(view_type, vk::ImageViewType::TYPE_2D);
    }

    #[test]
    #[should_panic(expected = "TextureDimension::D1 requires height == 1 and depth == 1")]
    fn d1_texture_dimension_rejects_non_1d_dimensions() {
        let desc = types::TextureDesc {
            dimension: types::TextureDimension::D1,
            dimensions: [16, 16, 1],
            ..Default::default()
        };

        let _ = texture_image_types(&desc);
    }

    #[test]
    #[should_panic(expected = "TextureDimension::D2 requires depth == 1")]
    fn d2_texture_dimension_rejects_depth_greater_than_one() {
        let desc = types::TextureDesc {
            dimension: types::TextureDimension::D2,
            dimensions: [16, 16, 4],
            ..Default::default()
        };

        let _ = texture_image_types(&desc);
    }

    #[test]
    fn sampled_only_textures_register_sampled_descriptor_with_read_only_layout() {
        let registration = texture_bindless_registration(types::ImageUsage::Sampled);

        assert_eq!(
            registration.sampled_layout,
            Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
        );
        assert_eq!(registration.storage_layout, None);
    }

    #[test]
    fn storage_textures_register_storage_descriptor_and_sampled_general_when_needed() {
        let storage_only = texture_bindless_registration(types::ImageUsage::Storage);
        let sampled_storage = texture_bindless_registration(types::ImageUsage::Sampled | types::ImageUsage::Storage);

        assert_eq!(storage_only.sampled_layout, None);
        assert_eq!(storage_only.storage_layout, Some(vk::ImageLayout::GENERAL));
        assert_eq!(sampled_storage.sampled_layout, Some(vk::ImageLayout::GENERAL));
        assert_eq!(sampled_storage.storage_layout, Some(vk::ImageLayout::GENERAL));
    }

    #[test]
    fn attachment_only_textures_are_not_bindless_registered() {
        let registration = texture_bindless_registration(types::ImageUsage::ColorAttachment);

        assert_eq!(registration.sampled_layout, None);
        assert_eq!(registration.storage_layout, None);
    }
}

impl VulkanResourceManager {
    fn create_compute_pipeline(
        &mut self,
        pipeline_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, types::ResourceError> {
        let compute_entry = pipeline_desc
            .stages
            .iter()
            .find(|stage| stage.stage == types::ShaderStage::Compute)
            .ok_or(types::ResourceError::MissingComputeShader)?;

        let mut spv = Cursor::new(&compute_entry.byte_code);
        let code = read_spv(&mut spv)?;
        let shader_info = vk::ShaderModuleCreateInfo::default().code(&code);
        let entry_point_name = CString::new(compute_entry.entry_point)?;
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
                .map_err(|(_, source)| types::ResourceError::ShaderCreation { source })?
        };

        let compute_pipeline = compute_pipelines[0];

        // Create handle with pipeline as primary, pipeline_layout as secondary
        let mut resources = self.device.resources.write().unwrap();
        let key = resources.shaders.insert(Some(ShaderMetadata {
            pipeline: compute_pipeline,
            shader_modules: vec![shader_module],
            _debug_name: pipeline_desc.debug_name.map(str::to_owned),
        }));

        Ok(types::Handle::new(key))
    }
}
