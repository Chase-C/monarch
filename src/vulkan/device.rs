use ash::{ vk, util::read_spv };
use log::debug;
use slotmap::{ SlotMap, DefaultKey };
use std::collections::HashMap;
use std::error::Error;
use std::ffi::CString;
use std::io::Cursor;
use std::sync::{ RwLock, Arc };

use crate::{
    allocate,
    frame,
    monarch::{ MonarchDevice, DeviceVariant},
    temp_allocator,
    types,
};

use super::{
    allocate::VulkanAllocator,
    frame::{ VulkanFrame, SwapchainFrame },
    swapchain::{ VulkanSwapchain, SwapchainInfo },
    types::{ VkBuffer, VkTexture, VkShader, VkBindGroupLayout, VkBindGroup, VkSemaphore },
};

pub(crate) struct VulkanDevice {
    pub(crate) device:            Arc<ash::Device>,
    pub(crate) physical_device:   vk::PhysicalDevice,
    pub(crate) memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub(crate) swapchain_info:    Option<Arc<SwapchainInfo>>,
    pub(crate) resources:         Arc<RwLock<DeviceResources>>,
    pub(crate) allocator:         allocate::Allocator<VulkanAllocator>,
    pub(crate) selector_indices:  HashMap<FrameType, usize>,
    pub(crate) pool_selectors:    Vec<CommandPoolSelector>,
}

pub(crate) struct VulkanDispatcherInternal {
    pub(crate) device:         Arc<ash::Device>,
    pub(crate) capabilities:   frame::Capabilities,
    pub(crate) priority:       types::Priority,
    pub(crate) queue:          vk::Queue,
    pub(crate) family_index:   u32,
    pub(crate) queue_index:    u32,
    pub(crate) temp_allocator: temp_allocator::TempAllocator,
    pub(crate) frames:         Vec<VulkanDispatchFrame>,
}

pub(crate) struct VulkanDispatchFrame {
    pub(crate) command_pool:      vk::CommandPool,
    pub(crate) primary_buffers:   Vec<vk::CommandBuffer>,
    pub(crate) secondary_buffers: Vec<vk::CommandBuffer>,
    pub(crate) sync_objects:      SyncObjects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FrameType {
}

pub(crate) struct TransferOperation {
    pub(crate) fence:     vk::Fence,
    pub(crate) semaphore: vk::Semaphore,
}

#[derive(Default)]
pub(crate) struct DeviceResources {
    pub(crate) shaders:            SlotMap<DefaultKey, VkShader>,
    pub(crate) buffers:            SlotMap<DefaultKey, VkBuffer>,
    pub(crate) textures:           SlotMap<DefaultKey, VkTexture>,
    pub(crate) bind_group_layouts: SlotMap<DefaultKey, VkBindGroupLayout>,
    pub(crate) bind_groups:        SlotMap<DefaultKey, VkBindGroup>,
    pub(crate) semaphores:         SlotMap<DefaultKey, VkSemaphore>,
}

pub(crate) struct CommandPoolSelector {
    pub(crate) pools: Vec<CommandPool>,
    pub(crate) index: usize,
}

pub(crate) struct CommandPool {
    pub(crate) queue:             vk::Queue,
    pub(crate) family_index:      u32,
    pub(crate) queue_index:       u32,
    pub(crate) command_pool:      vk::CommandPool,
    pub(crate) primary_buffers:   Vec<vk::CommandBuffer>,
    pub(crate) secondary_buffers: Vec<vk::CommandBuffer>,
    pub(crate) sync_objects:      SyncObjects,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SyncObjects {
    pub(crate) image_acquired:  types::Handle<types::Semaphore>,
    pub(crate) render_finished: types::Handle<types::Semaphore>,
    pub(crate) in_flight_fence: vk::Fence,
}

impl CommandPoolSelector {
    pub(crate) fn next(&mut self) -> &mut CommandPool {
        let len = self.pools.len();
        let pool = &mut self.pools[self.index];
        self.index = (self.index + 1) % len;
        pool
    }
}

impl VulkanDevice {
    pub fn create_bind_group_layout(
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

        let mut layout_create_info = vk::DescriptorSetLayoutCreateInfo::builder();
        let mut flags = layout_desc.variable_binding.map(|variable_binding| {
            bindings.push(vk::DescriptorSetLayoutBinding {
                binding:          layout_desc.bindings.len() as _,
                descriptor_type:  variable_binding.binding_type.into(),
                descriptor_count: variable_binding.count,
                stage_flags:      variable_binding.shader_stage.into(),
                ..Default::default()
            });

            let mut flags = layout_desc.bindings.iter().map(|_| { vk::DescriptorBindingFlags::empty() }).collect::<Vec<_>>();
            flags.push(
                // Use a variable number of descriptors in an array
                vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT |
                // Can update a descriptor while its still bound to a command buffer
                vk::DescriptorBindingFlags::UPDATE_AFTER_BIND |
                // Can update a bound descriptor while its command buffer is executing
                vk::DescriptorBindingFlags::UPDATE_UNUSED_WHILE_PENDING |
                // A descriptor only needs to be bounds if its used by a shader
                vk::DescriptorBindingFlags::PARTIALLY_BOUND,
            );

            (vk::DescriptorSetLayoutBindingFlagsCreateInfo::builder(), flags)
        });

        if let Some((layout_binding_flags, flags)) = flags.as_mut() {
            *layout_binding_flags = vk::DescriptorSetLayoutBindingFlagsCreateInfo::builder().binding_flags(flags);
            layout_create_info = layout_create_info
                .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
                .push_next(layout_binding_flags);
        }

        layout_create_info = layout_create_info.bindings(&bindings);
        let descriptor_set_layout = unsafe {
            self.device.create_descriptor_set_layout(&layout_create_info, None)?
        };

        let mut resources = self.resources.write().unwrap();
        let key = resources.bind_group_layouts.insert(VkBindGroupLayout {
            descriptor_set_layout,
            layout_bindings:   bindings,
            update_after_bind: layout_desc.variable_binding.is_some(),
        });

        Ok(types::Handle::new(key))
    }

    pub fn create_bind_group(
        &self,
        bind_group_desc: &types::BindGroupDesc,
    ) -> Result<types::Handle<types::BindGroup>, Box<dyn Error>> {
        let resources = self.resources.read().unwrap();
        let bind_group_layout = resources.bind_group_layouts
            .get(bind_group_desc.layout.key)
            .ok_or("Unable to find bind group layout")?;

        if bind_group_desc.bindings.len() != bind_group_layout.layout_bindings.len() {
            return Err("Bind group layout and bind group descriptor have different number of bindings".into());
        }

        let descriptor_pool_sizes = std::iter::zip(
            bind_group_desc.bindings.iter(),
            bind_group_layout.layout_bindings.iter(),
        ).map(|(binding, layout)| vk::DescriptorPoolSize {
            ty:               binding.get_type().into(),
            descriptor_count: layout.descriptor_count,
        })
        .collect::<Vec<_>>();

        let mut descriptor_pool_create_info = vk::DescriptorPoolCreateInfo::builder()
            .pool_sizes(&descriptor_pool_sizes)
            .max_sets(1);

        if bind_group_layout.update_after_bind {
            descriptor_pool_create_info = descriptor_pool_create_info
                .flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND);
        }

        let descriptor_pool = unsafe {
            self.device.create_descriptor_pool(&descriptor_pool_create_info, None)?
        };

        let descriptor_counts = bind_group_layout.layout_bindings
            .iter()
            .map(|layout| layout.descriptor_count)
            .collect::<Vec<_>>();

        let mut variable_allocate_info = vk::DescriptorSetVariableDescriptorCountAllocateInfo::builder()
            .descriptor_counts(&descriptor_counts);

        let set_layouts = [ bind_group_layout.descriptor_set_layout ];
        let descriptor_set_allocate_info = vk::DescriptorSetAllocateInfo::builder()
            .descriptor_pool(descriptor_pool)
            .set_layouts(&set_layouts)
            .push_next(&mut variable_allocate_info);

        let descriptor_set = unsafe {
            self.device.allocate_descriptor_sets(&descriptor_set_allocate_info)?[0]
        };

        let mut resources = self.resources.write().unwrap();
        let key = resources.bind_groups.insert(VkBindGroup {
            descriptor_pool,
            descriptor_set,
        });

        Ok(types::Handle::new(key))
    }

    pub fn create_shader(
        &self,
        shader_desc: &types::ShaderDesc,
    ) -> Result<types::Handle<types::Shader>, Box<dyn Error>> {
        let resources = self.resources.read().unwrap();
        let bind_group_layouts = shader_desc.bind_groups
            .iter()
            .map(|layout| {
                resources.bind_group_layouts.get(layout.key)
            })
            .collect::<Vec<_>>();

        if bind_group_layouts.iter().any(|layout| layout.is_none()) {
            return Err("Unable to find bind group layout".into());
        }

        let descriptor_set_layouts = bind_group_layouts
            .iter()
            .map(|layout| layout.unwrap().descriptor_set_layout)
            .collect::<Vec<_>>();

        let mut vertex_spv       = Cursor::new(&shader_desc.vertex_shader.byte_code);
        let mut fragment_spv     = Cursor::new(&shader_desc.fragment_shader.byte_code);
        let vertex_code          = read_spv(&mut vertex_spv)?;
        let fragment_code        = read_spv(&mut fragment_spv)?;
        let vertex_shader_info   = vk::ShaderModuleCreateInfo::builder().code(&vertex_code);
        let fragment_shader_info = vk::ShaderModuleCreateInfo::builder().code(&fragment_code);

        let vertex_shader_module = unsafe {
            self.device.create_shader_module(&vertex_shader_info, None)?
        };

        let fragment_shader_module = unsafe {
            self.device.create_shader_module(&fragment_shader_info, None)?
        };

        let vertex_entry_name   = CString::new(shader_desc.vertex_shader.entry_point.clone())?;
        let fragment_entry_name = CString::new(shader_desc.fragment_shader.entry_point.clone())?;

        let shader_stage_create_infos = [
            vk::PipelineShaderStageCreateInfo {
                module: vertex_shader_module,
                p_name: vertex_entry_name.as_ptr(),
                stage:  vk::ShaderStageFlags::VERTEX,
                ..Default::default()
            },
            vk::PipelineShaderStageCreateInfo {
                module: fragment_shader_module,
                p_name: fragment_entry_name.as_ptr(),
                stage:  vk::ShaderStageFlags::FRAGMENT,
                ..Default::default()
            },
        ];

        let layout_create_info = vk::PipelineLayoutCreateInfo::builder()
            .set_layouts(&descriptor_set_layouts);

        let pipeline_layout = unsafe {
            self.device.create_pipeline_layout(&layout_create_info, None)?
        };

        let mut vertex_input_binding_descriptions   = Vec::new();
        let mut vertex_input_attribute_descriptions = Vec::new();

        for (i, buffer_binding) in shader_desc.graphics_state.buffer_bindings.iter().enumerate() {
            vertex_input_binding_descriptions.push(vk::VertexInputBindingDescription {
                binding:    i as u32,
                stride:     buffer_binding.stride,
                input_rate: buffer_binding.input_rate.into(),
            });

            for (j, attribute) in buffer_binding.attributes.iter().enumerate() {
                vertex_input_attribute_descriptions.push(vk::VertexInputAttributeDescription {
                    location: j as u32,
                    binding:  i as u32,
                    format:   attribute.format.into(),
                    offset:   attribute.offset,
                });
            }
        }

        let vertex_input_state_info = vk::PipelineVertexInputStateCreateInfo::builder()
            .vertex_attribute_descriptions(&vertex_input_attribute_descriptions)
            .vertex_binding_descriptions(&vertex_input_binding_descriptions);

        let vertex_input_assembly_state_info = vk::PipelineInputAssemblyStateCreateInfo::builder()
            .topology(shader_desc.graphics_state.primitive_topology.into());

        let mut rasterization_info = vk::PipelineRasterizationStateCreateInfo::builder()
            .front_face(shader_desc.graphics_state.front_face.into())
            .line_width(shader_desc.graphics_state.line_width)
            .polygon_mode(shader_desc.graphics_state.polygon_mode.into());

        if shader_desc.graphics_state.enable_cull {
            rasterization_info = rasterization_info.cull_mode(vk::CullModeFlags::BACK);
        }

        let multisample_state_info = vk::PipelineMultisampleStateCreateInfo::builder()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);

        let mut depth_state_info = vk::PipelineDepthStencilStateCreateInfo::builder();

        if let Some(depth_test) = shader_desc.graphics_state.depth_test.as_ref() {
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

        if let Some(stencil_test) = shader_desc.graphics_state.stencil_test.as_ref() {
            depth_state_info = depth_state_info
                .stencil_test_enable(true)
                .front(stencil_test.front.clone().into())
                .back(stencil_test.back.clone().into());
        } else {
            let noop_stencil_state = vk::StencilOpState::builder()
                .fail_op(vk::StencilOp::KEEP)
                .pass_op(vk::StencilOp::KEEP)
                .depth_fail_op(vk::StencilOp::KEEP)
                .compare_op(vk::CompareOp::ALWAYS)
                .build();

            depth_state_info = depth_state_info
                .stencil_test_enable(false)
                .front(noop_stencil_state)
                .back(noop_stencil_state);
        }

        let (mut color_blend_state, attachments) = match &shader_desc.graphics_state.blend_state {
            None => {
                let blend_attachments = shader_desc.graphics_state.color_formats.iter()
                    .map(|_| vk::PipelineColorBlendAttachmentState {
                        blend_enable: 0,
                        src_color_blend_factor: vk::BlendFactor::ONE,
                        dst_color_blend_factor: vk::BlendFactor::ZERO,
                        color_blend_op:         vk::BlendOp::ADD,
                        src_alpha_blend_factor: vk::BlendFactor::ONE,
                        dst_alpha_blend_factor: vk::BlendFactor::ZERO,
                        alpha_blend_op:         vk::BlendOp::ADD,
                        color_write_mask:       vk::ColorComponentFlags::RGBA,
                    })
                    .collect::<Vec<_>>();
                (vk::PipelineColorBlendStateCreateInfo::builder(), blend_attachments)
            },
            Some(types::BlendState { attachments, constant_color }) => {
                let blend_attachments = attachments
                    .iter()
                    .map(|attachment| match attachment {
                        None => vk::PipelineColorBlendAttachmentState { blend_enable: 0, ..Default::default() },
                        Some(attachment) => vk::PipelineColorBlendAttachmentState {
                                blend_enable: 1,
                                src_color_blend_factor: attachment.src_color_factor.into(),
                                dst_color_blend_factor: attachment.dst_color_factor.into(),
                                color_blend_op:         attachment.color_op.into(),
                                src_alpha_blend_factor: attachment.src_alpha_factor.into(),
                                dst_alpha_blend_factor: attachment.dst_alpha_factor.into(),
                                alpha_blend_op:         attachment.alpha_op.into(),
                                color_write_mask:       vk::ColorComponentFlags::RGBA,
                        }
                    })
                    .collect::<Vec<_>>();

                let mut color_blend_state = vk::PipelineColorBlendStateCreateInfo::builder();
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
        let dynamic_state       = [ vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR ];
        let viewport_state_info = vk::PipelineViewportStateCreateInfo::builder().scissor_count(1).viewport_count(1);
        let dynamic_state_info  = vk::PipelineDynamicStateCreateInfo::builder().dynamic_states(&dynamic_state);

        let color_attachment_formats = shader_desc.graphics_state.color_formats
            .iter()
            .map(|&format| format.into())
            .collect::<Vec<_>>();

        let mut rendering_create_info = vk::PipelineRenderingCreateInfo::builder()
            .color_attachment_formats(&color_attachment_formats);

        if let Some(depth_stencil_format) = shader_desc.graphics_state.depth_stencil_format {
            rendering_create_info = rendering_create_info
                .depth_attachment_format(depth_stencil_format.into())
                .stencil_attachment_format(depth_stencil_format.into());
        }

        let graphic_pipeline_info = vk::GraphicsPipelineCreateInfo::builder()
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
            .push_next(&mut rendering_create_info)
            .build();

        let graphics_pipelines = unsafe {
            self.device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[ graphic_pipeline_info ], None)
                .expect("Unable to create graphics pipeline")
        };

        drop(resources);

        let graphic_pipeline = graphics_pipelines[0];
        let mut resources = self.resources.write().unwrap();
        let key = resources.shaders.insert(VkShader {
            pipeline: graphic_pipeline,
            pipeline_layout,
            shader_modules: vec![
                vertex_shader_module,
                fragment_shader_module,
            ],
        });

        Ok(types::Handle::new(key))
    }

    pub(crate) fn begin_frame<'a, T: frame::FrameType<'a>>(
        &'a mut self,
        desc: types::BeginFrameDesc<'a, T>,
    ) -> Result<VulkanFrame<'a>, Box<dyn Error>> {
        let device    = &self.device;
        let resources = &self.resources;

        let command_pool: &mut CommandPool = todo!();
        // let command_pool = match T::CAPABILITIES {
        //     frame::Capabilities::Graphics => self.graphics_pools.next(),
        //     frame::Capabilities::Compute  => self.compute_pools.next(),
        //     frame::Capabilities::Transfer => self.transfer_pools.next(),
        //     frame::Capabilities::All      => self.graphics_pools.next(),
        // };

        unsafe {
            self.device.wait_for_fences(&[ command_pool.sync_objects.in_flight_fence ], true, std::u64::MAX)?;
            self.device.reset_fences(&[ command_pool.sync_objects.in_flight_fence ])?;
            self.device.reset_command_pool(command_pool.command_pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?;
        }

        let command_buffer = command_pool.primary_buffers.pop().unwrap_or_else(|| unsafe {
            self.device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::builder()
                .command_pool(command_pool.command_pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1)
            ).unwrap()[0]
        });

        unsafe {
            self.device.begin_command_buffer(command_buffer, &vk::CommandBufferBeginInfo::builder())?;
        }

        let swapchain = desc.swapchain.map(|swapchain| -> Result<SwapchainFrame, Box<dyn Error>> {
            let swapchain: &VulkanSwapchain = swapchain.try_into()?;
            let resources         = self.resources.read().unwrap();
            let acquire_semaphore = resources.semaphores.get(command_pool.sync_objects.image_acquired.key).ok_or("Unable to find semaphore")?;
            let swapchain_image   = swapchain.next_image(&acquire_semaphore)?;

            let image_memory_barrier = vk::ImageMemoryBarrier2::builder()
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .src_access_mask(vk::AccessFlags2::NONE)
                .src_stage_mask(vk::PipelineStageFlags2::NONE)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .image(swapchain_image.image)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    level_count: 1,
                    layer_count: 1,
                    ..Default::default()
                })
                .build();

            let barriers = [ image_memory_barrier ];
            let dependency_info = vk::DependencyInfo::builder()
                .image_memory_barriers(&barriers);

            unsafe {
                self.device.cmd_pipeline_barrier2(command_buffer, &dependency_info);
            }

            Ok(SwapchainFrame {
                swapchain_image,
                swapchain:        &swapchain.swapchain_info.swapchain,
                swapchain_loader: &swapchain.swapchain_info.swapchain_loader,
                present_queue:    swapchain.present_queue,
            })
        }).transpose()?;

        Ok(VulkanFrame {
            device,
            resources,
            command_pool,
            command_buffer,
            swapchain,
        })
    }

    pub(crate) fn create_buffer(
        &mut self,
        buffer_desc: &types::BufferDesc,
    ) -> Result<types::Handle<types::Buffer>, Box<dyn Error>> {
        let buffer_create_info = vk::BufferCreateInfo::builder()
            .size(buffer_desc.size as u64)
            .usage(buffer_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe {
            self.device.create_buffer(&buffer_create_info, None)?
        };

        let allocation = self.allocator.allocate(allocate::AllocationCreateDesc {
            name:     &buffer_desc.debug_name.clone().unwrap_or("Unnamed Buffer".into()),
            location: buffer_desc.location.into(),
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
        let key       = self.resources.write().unwrap().buffers.insert(vk_buffer);

        Ok(types::Handle::new(key))
    }

    pub(crate) fn create_texture(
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

        let image_create_info = vk::ImageCreateInfo::builder()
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
            self.device.create_image(&image_create_info, None)?
        };

        let allocation = self.allocator.allocate(allocate::AllocationCreateDesc {
            name:     &texture_desc.debug_name.clone().unwrap_or("Unnamed Buffer".into()),
            location: allocate::MemoryLocation::GpuOnly,
            layout:   allocate::MemoryLayout::Tiled,
            scheme:   allocate::AllocationScheme::ManagedImage(image),
        })?;

        unsafe {
            self.device.bind_image_memory(
                image,
                allocation.memory().device_memory,
                allocation.offset() as _,
            )?
        };

        let image_view_create_info = vk::ImageViewCreateInfo::builder()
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
            self.device.create_image_view(&image_view_create_info, None)?
        };

        let sampler = texture_desc.sampler.as_ref().map(|sampler_desc| {
            let sampler_create_info = vk::SamplerCreateInfo::builder()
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
                self.device.create_sampler(&sampler_create_info, None)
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

        let key = self.resources.write().unwrap().textures.insert(texture);
        Ok(types::Handle::new(key))
    }

    pub(crate) fn copy_slice_to_buffer<T: Copy>(
        &self,
        buffer: types::Handle<types::Buffer>,
        slice:  &[T],
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.resources.read().unwrap();
        let buffer    = resources.buffers.get(buffer.key).unwrap();

        if let Some(mut slab) = buffer.allocation.as_ref().and_then(|alloc| alloc.mapped_slab()) {
            presser::copy_from_slice_to_offset(slice, &mut slab, 0);
        } else {
            return Err("Buffer is not mappable".into());
        }

        Ok(())
    }

    pub(crate) fn create_temp_buffer(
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

    pub(crate) fn upload_texture(
        &mut self,
        upload_desc: &types::TextureUploadDesc,
    ) -> Result<(), Box<dyn Error>> {
        /*
        let resources = self.resources.read().unwrap();
        let texture   = resources.textures.get(texture.key).unwrap();

        let staging_buffer = self.create_buffer(&types::BufferDesc {
            debug_name: Some("Staging Buffer".into()),
            size:       data.len() as _,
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

        let mut command_buffer = self.begin_single_time_commands()?;

        let mut barrier = vk::ImageMemoryBarrier::builder()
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
            self.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier.build()],
            );
        }

        let mut region = vk::BufferImageCopy::builder()
            .buffer_offset(0)
            .buffer_row_length(0)
            .buffer_image_height(0)
            .image_subresource(vk::ImageSub
        */
        todo!()
    }
}

impl Drop for VulkanDevice {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping VulkanDevice");
            self.device.device_wait_idle().unwrap();

            // self.graphics_pools.pools.iter().for_each(|pool| {
            //     self.device.destroy_command_pool(pool.command_pool, None);
            //     self.device.destroy_fence(pool.sync_objects.in_flight_fence, None);
            // });
            //
            // self.compute_pools.pools.iter().for_each(|pool| {
            //     self.device.destroy_command_pool(pool.command_pool, None);
            //     self.device.destroy_fence(pool.sync_objects.in_flight_fence, None);
            // });
            //
            // self.transfer_pools.pools.iter().for_each(|pool| {
            //     self.device.destroy_command_pool(pool.command_pool, None);
            //     self.device.destroy_fence(pool.sync_objects.in_flight_fence, None);
            // });

            let resources = self.resources.write().unwrap();
            resources.shaders.iter().for_each(|(_, shader)| {
                shader.shader_modules.iter().for_each(|module| {
                    self.device.destroy_shader_module(*module, None);
                });
                self.device.destroy_pipeline_layout(shader.pipeline_layout, None);
                self.device.destroy_pipeline(shader.pipeline, None);
            });

            resources.buffers.iter().for_each(|(_, buffer)| {
                self.device.destroy_buffer(buffer.buffer, None);
            });

            resources.textures.iter().for_each(|(_, texture)| {
                self.device.destroy_image_view(texture.image_view, None);
                if let Some(sampler) = texture.sampler {
                    self.device.destroy_sampler(sampler, None);
                }
                if !texture.swapchain_image {
                    self.device.destroy_image(texture.image, None);
                }
            });

            resources.bind_group_layouts.iter().for_each(|(_, layout)| {
                self.device.destroy_descriptor_set_layout(layout.descriptor_set_layout, None);
            });

            resources.bind_groups.iter().for_each(|(_, group)| {
                self.device.destroy_descriptor_pool(group.descriptor_pool, None);
            });

            resources.semaphores.iter().for_each(|(_, semaphore)| {
                self.device.destroy_semaphore(*semaphore, None);
            });

            self.swapchain_info.as_ref().map(|swapchain_info| {
                swapchain_info.swapchain_loader.destroy_swapchain(swapchain_info.swapchain, None);
            });

            self.device.destroy_device(None);
        }
    }
}

impl<'a> TryFrom<&'a MonarchDevice> for &'a VulkanDevice {
    type Error = Box<dyn Error>;

    fn try_from(device: &'a MonarchDevice) -> Result<Self, Self::Error> {
        match &device.0 {
            DeviceVariant::Vulkan(device) => Ok(device),
            //_ => Err("device is not a Vulkan device".into()),
        }
    }
}

impl<'a> TryFrom<&'a mut MonarchDevice> for &'a mut VulkanDevice {
    type Error = Box<dyn Error>;

    fn try_from(device: &'a mut MonarchDevice) -> Result<Self, Self::Error> {
        match &mut device.0 {
            DeviceVariant::Vulkan(device) => Ok(device),
            //_ => Err("device is not a Vulkan device".into()),
        }
    }
}
