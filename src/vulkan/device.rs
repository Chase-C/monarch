use ash::util::read_spv;
use ash::vk::ColorComponentFlags;
use ash::{ Device, vk };
use slotmap::{ SlotMap, DefaultKey };
use std::error::Error;
use std::ffi::CString;
use std::io::Cursor;

use crate::device::BackendDevice;
use crate::types::{
    Handle,
    BlendState, Shader, ShaderDesc,
};

use super::super::allocate::allocator::Allocator;
use super::allocate::VulkanAllocator;
use super::types::{
    VkBuffer, VkImage, VkShader,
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
    pub device:            Device,
    pub physical_device:   vk::PhysicalDevice,
    pub memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub allocator:         Allocator<VulkanAllocator>,
    pub queue_layout:      QueueLayout,
    pub objects:           DeviceResources,
}

#[derive(Default)]
pub struct DeviceResources {
    pub shaders: SlotMap<DefaultKey, VkShader>,
    pub buffers: SlotMap<DefaultKey, VkBuffer>,
    pub images:  SlotMap<DefaultKey, VkImage>,
}

impl BackendDevice for VulkanDevice { }

impl VulkanDevice {
    pub fn create_shader(
        &self,
        shader_desc: &ShaderDesc,
    ) -> Result<Handle<Shader>, Box<dyn Error>> {
        let mut vertex_spv       = Cursor::new(shader_desc.vertex_shader.byte_code);
        let mut fragment_spv     = Cursor::new(shader_desc.fragment_shader.byte_code);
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

        let vertex_entry_name   = CString::new(shader_desc.vertex_shader.entry_point)?;
        let fragment_entry_name = CString::new(shader_desc.fragment_shader.entry_point)?;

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

        let decriptor_set_layouts = shader_desc.bind_groups
            .iter()
            .map(|bind_group| {
                let mut bindings = Vec::new();

                for (i, binding) in bind_group.bindings.iter().enumerate() {
                    bindings.push(vk::DescriptorSetLayoutBinding {
                        binding: i as u32,
                        descriptor_type: binding.descriptor_type.into(),
                        descriptor_count: 1,
                        stage_flags: binding.shader_stage.into(),
                        ..Default::default()
                    });
                }

                let layout_create_info = vk::DescriptorSetLayoutCreateInfo::builder()
                    .bindings(&bindings);

                unsafe {
                    self.device.create_descriptor_set_layout(&layout_create_info, None)?
                }
            });

        let layout_create_info = vk::PipelineLayoutCreateInfo::builder()
            .set_layouts(set_layouts);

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

        if let Some(depth_test) = shader_desc.graphics_state.depth_test {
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

        if let Some(stencil_test) = shader_desc.graphics_state.stencil_test {
            depth_state_info = depth_state_info
                .stencil_test_enable(true)
                .front(stencil_test.front.into())
                .back(stencil_test.back.into());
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

        let color_blend_state = match shader_desc.graphics_state.blend_state {
            BlendState::None => { vk::PipelineColorBlendStateCreateInfo::builder() },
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

                let mut color_blend_state = vk::PipelineColorBlendStateCreateInfo::builder().attachments(&blend_attachments);
                if let Some(constant_color) = constant_color {
                    color_blend_state = color_blend_state.blend_constants([
                        constant_color.r,
                        constant_color.g,
                        constant_color.b,
                        constant_color.a,
                    ]);
                }
                color_blend_state
            },
            BlendState::Logic { operation } => {
                vk::PipelineColorBlendStateCreateInfo::builder().logic_op_enable(true).logic_op(operation.into())
            },
        };

        // Viewport and Scissor are set dynamically
        let dynamic_state       = [ vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR ];
        let viewport_state_info = vk::PipelineViewportStateCreateInfo::builder().scissor_count(1).viewport_count(1);
        let dynamic_state_info  = vk::PipelineDynamicStateCreateInfo::builder().dynamic_states(&dynamic_state);

        let color_attachment_formats = shader_desc.graphics_state.color_attachment_formats
            .iter()
            .map(|&format| format.into())
            .collect::<Vec<_>>();

        let mut rendering_create_info = vk::PipelineRenderingCreateInfo::builder()
            .color_attachment_formats(&color_attachment_formats);

        if let Some(depth_attachment_format) = shader_desc.graphics_state.depth_attachment_format {
            rendering_create_info = rendering_create_info.depth_attachment_format(depth_attachment_format.into());
        }

        if let Some(stencil_attachment_format) = shader_desc.graphics_state.stencil_attachment_format {
            rendering_create_info = rendering_create_info.stencil_attachment_format(stencil_attachment_format.into());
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
        let key = self.objects.shaders.insert(VkShader {
            pipeline: graphic_pipeline,
        });

        Ok(Handle::new(key))
    }
}

impl Drop for VulkanDevice {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_device(None);
        }
    }
}
