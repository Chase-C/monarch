use ash::util::read_spv;
use ash::vk::{ ColorComponentFlags, DescriptorBindingFlags };
use ash::{ Device, vk };
use slotmap::{ SlotMap, DefaultKey };
use std::error::Error;
use std::ffi::CString;
use std::io::Cursor;
use std::sync::RwLock;

//use crate::backend::BackendRenderPassDesc;
use crate::device::BackendDevice;
use crate::render_pass::RenderPassDesc;
use crate::types::{
    Handle,
    BlendState, Shader, ShaderDesc, BindGroupLayout, BindGroupLayoutDesc, BindGroup, BindGroupDesc,
};

use super::super::allocate::allocator::Allocator;
use super::allocate::VulkanAllocator;
//use super::backend::VulkanBackend;
use super::render_pass::VulkanRenderPass;
use super::swapchain::VulkanFrame;
use super::types::{
    VkBuffer, VkImage, VkShader, VkBindGroupLayout, VkBindGroup,
};

pub(crate) struct QueueContainer {
    pub(crate) queue:           vk::Queue,
    pub(crate) family_index:    u32,
    pub(crate) queue_index:     u32,
    pub(crate) command_pool:    vk::CommandPool,
    pub(crate) command_buffers: Vec<vk::CommandBuffer>,
}

pub(crate) struct QueueLayout {
    pub(crate) graphics_container: QueueContainer,
    pub(crate) compute_container:  QueueContainer,
    pub(crate) transfer_container: QueueContainer,
}

pub(crate) struct VulkanDevice {
    pub(crate) device:            Device,
    pub(crate) physical_device:   vk::PhysicalDevice,
    pub(crate) memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub(crate) allocator:         Allocator<VulkanAllocator>,
    pub(crate) queue_layout:      QueueLayout,
    pub(crate) resources:         RwLock<DeviceResources>,
}

#[derive(Default)]
pub(crate) struct DeviceResources {
    pub(crate) shaders:            SlotMap<DefaultKey, VkShader>,
    pub(crate) buffers:            SlotMap<DefaultKey, VkBuffer>,
    pub(crate) images:             SlotMap<DefaultKey, VkImage>,
    pub(crate) bind_group_layouts: SlotMap<DefaultKey, VkBindGroupLayout>,
    pub(crate) bind_groups:        SlotMap<DefaultKey, VkBindGroup>,
}

impl BackendDevice for VulkanDevice { }

impl VulkanDevice {
    pub fn create_bind_group_layout(
        &self,
        layout_desc: &BindGroupLayoutDesc,
    ) -> Result<Handle<BindGroupLayout>, Box<dyn Error>> {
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

            let mut flags = layout_desc.bindings.iter().map(|_| { DescriptorBindingFlags::empty() }).collect::<Vec<_>>();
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

        Ok(Handle::new(key))
    }

    pub fn create_bind_group(
        &self,
        bind_group_desc: &BindGroupDesc,
    ) -> Result<Handle<BindGroup>, Box<dyn Error>> {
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

        Ok(Handle::new(key))
    }

    pub fn create_shader(
        &self,
        shader_desc: &ShaderDesc,
    ) -> Result<Handle<Shader>, Box<dyn Error>> {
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

        let layout_create_info = vk::PipelineLayoutCreateInfo::builder()
            .set_layouts(&descriptor_set_layouts);

        let pipeline_layout = unsafe {
            self.device.create_pipeline_layout(&layout_create_info, None)?
        };

        let mut vertex_input_binding_descriptions   = Vec::new();
        let mut vertex_input_attribute_descriptions = Vec::new();

        for (i, buffer_binding) in shader_desc.graphics_state.buffer_bindings.iter().enumerate() {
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
            BlendState::None => { (vk::PipelineColorBlendStateCreateInfo::builder(), Vec::new()) },
            BlendState::Blend { attachments, constant_color } => {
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
                                color_write_mask:       ColorComponentFlags::RGBA,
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
            BlendState::Logic { operation } => {
                (vk::PipelineColorBlendStateCreateInfo::builder()
                    .logic_op_enable(true)
                    .logic_op(operation.clone().into()), Vec::new())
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

        let graphic_pipeline = graphics_pipelines[0];
        drop(resources);
        let mut resources = self.resources.write().unwrap();
        let key = resources.shaders.insert(VkShader {
            pipeline: graphic_pipeline,
        });

        Ok(Handle::new(key))
    }

    pub fn begin_render_pass<'a>(
        &mut self,
        desc: RenderPassDesc<'a>,
    ) -> Result<VulkanRenderPass<'a>, Box<dyn Error>> {
        let frame: VulkanFrame<'_> = desc.frame.try_into()?;
        let bounds = desc.draw_area.bounds
            .map(|bounds| bounds.into())
            .unwrap_or_else(|| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: frame.swapchain_image.image_extent,
            });

        let viewport = desc.draw_area.viewport
            .map(|viewport| viewport.into())
            .unwrap_or_else(|| vk::Viewport {
                x:         0.0,
                y:         0.0,
                width:     frame.swapchain_image.image_extent.width  as f32,
                height:    frame.swapchain_image.image_extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            });

        let scissor = desc.draw_area.scissor
            .map(|scissor| scissor.into())
            .unwrap_or_else(|| vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: frame.swapchain_image.image_extent,
            });

        let command_buffer = self.queue_layout.graphics_container.command_buffers
            .pop()
            .unwrap_or_else(|| {
                let command_buffer_allocate_info = vk::CommandBufferAllocateInfo::builder()
                    .command_pool(self.queue_layout.graphics_container.command_pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1);

                unsafe {
                    self.device
                        .allocate_command_buffers(&command_buffer_allocate_info)
                        .expect("Unable to allocate command buffer")[0]
                }
            });

        let resources = self.resources.read().unwrap();
        let color_attachments = desc.color_attachments.iter()
            .map(|attachment| {
                let image = resources.images.get(attachment.key)
                    .ok_or("Unable to find image")?;

                Ok(vk::RenderingAttachmentInfo {
                    image_view:   image.image_view,
                    image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
                    load_op:      vk::AttachmentLoadOp::CLEAR,
                    store_op:     vk::AttachmentStoreOp::STORE,
                    clear_value:  vk::ClearValue {
                        color: vk::ClearColorValue { float32: [ 0.0, 0.0, 0.0, 1.0 ] },
                    },
                    ..Default::default()
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        let mut rendering_info = vk::RenderingInfo::builder()
            .color_attachments(&color_attachments)
            .layer_count(1)
            .render_area(bounds);

        let attachment_info = if let Some(depth_stencil_attachment) = desc.depth_stencil_attachment {
            let image = resources.images.get(depth_stencil_attachment.key)
                .ok_or("Unable to find image")?;

            Some(vk::RenderingAttachmentInfo {
                image_view:   image.image_view,
                image_layout: vk::ImageLayout::ATTACHMENT_OPTIMAL_KHR,
                load_op:      vk::AttachmentLoadOp::CLEAR,
                store_op:     vk::AttachmentStoreOp::STORE,
                clear_value:  vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 },
                },
                ..Default::default()
            })
        } else {
            None
        };

        if let Some(attachment_info) = attachment_info.as_ref() {
            rendering_info = rendering_info
                .depth_attachment(attachment_info)
                .stencil_attachment(attachment_info);
        }

        let frame_image = resources.images.get(frame.swapchain_image.image_handle.key).ok_or("Unable to find image")?;
        let image_memory_barrier = vk::ImageMemoryBarrier::builder()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .image(frame_image.image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            })
            .build();

        unsafe {
            self.device.begin_command_buffer(command_buffer, &vk::CommandBufferBeginInfo::builder())?;
            self.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[ image_memory_barrier ],
            );
            self.device.cmd_begin_rendering(command_buffer, &rendering_info);
            self.device.cmd_set_viewport(command_buffer, 0, &[ viewport ]);
            self.device.cmd_set_scissor(command_buffer, 0, &[ scissor ]);
        }

        Ok(VulkanRenderPass {
            command_buffer,
            frame,
        })
    }

    pub fn end_render_pass(
        &mut self,
        render_pass: VulkanRenderPass,
    ) -> Result<(), Box<dyn Error>> {
        let resources = self.resources.read().unwrap();
        let frame_image = resources.images.get(render_pass.frame.swapchain_image.image_handle.key).ok_or("Unable to find image")?;
        let image_memory_barrier = vk::ImageMemoryBarrier::builder()
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .image(frame_image.image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                level_count: 1,
                layer_count: 1,
                ..Default::default()
            })
            .build();

        let command_buffer    = render_pass.command_buffer;
        let wait_semaphores   = [ render_pass.frame.sync_objects.image_acquired ];
        let wait_mask         = [ vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT ];
        let signal_semaphores = [ render_pass.frame.sync_objects.render_finished ];

        unsafe {
            self.device.cmd_end_rendering(command_buffer);
            self.device.cmd_pipeline_barrier(
                command_buffer,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[ image_memory_barrier ],
            );
            self.device.end_command_buffer(command_buffer)?;
            self.queue_layout.graphics_container.command_buffers.push(command_buffer);

            let command_buffers = [ render_pass.command_buffer ];
            let submit_info = vk::SubmitInfo::builder()
                .wait_semaphores(&wait_semaphores)
                .wait_dst_stage_mask(&wait_mask)
                .command_buffers(&command_buffers)
                .signal_semaphores(&signal_semaphores)
                .build();

            self.device
                .queue_submit(
                    self.queue_layout.graphics_container.queue,
                    &[ submit_info ],
                    render_pass.frame.sync_objects.in_flight_fence,
                )
                .expect("queue submit failed.");

        }
        Ok(())
    }
}

impl Drop for VulkanDevice {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_device(None);
        }
    }
}
