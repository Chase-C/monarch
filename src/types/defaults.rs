use crate::{
    allocate::types::MemoryLocation,
    types::{ compound::*, primitives::*, resources::* }, frame::{FrameType, self},
};

impl Default for ShaderDesc {
    fn default() -> Self {
        Self {
            debug_name:      None,
            vertex_shader:   ShaderEntry::default(),
            fragment_shader: ShaderEntry::default(),
            bind_groups:     Vec::new(),
            graphics_state:  GraphicsStateDesc::default(),
        }
    }
}

impl Default for ShaderEntry {
    fn default() -> Self {
        Self {
            byte_code:   Vec::new(),
            entry_point: "main".to_string(),
        }
    }
}

impl Default for GraphicsStateDesc {
    fn default() -> Self {
        Self {
            depth_test:           None,
            stencil_test:         None,
            blend_state:          None,
            primitive_topology:   PrimitiveTopology::TriangleList,
            enable_cull:          false,
            front_face:           FrontFace::Clockwise,
            line_width:           1.0,
            polygon_mode:         PolygonMode::Fill,
            buffer_bindings:      Vec::new(),
            color_formats:        Vec::new(),
            depth_stencil_format: None,
        }
    }
}

impl Default for PassRendererDesc {
    fn default() -> Self {
        Self {
            draw_area:                DrawArea::default(),
            color_attachments:        Vec::new(),
            depth_stencil_attachment: None,
        }
    }
}

impl<'a> Default for BeginFrameDesc<'a, frame::Graphics> {
    fn default() -> Self {
        Self {
            frame_type:    frame::Graphics,
            swapchain:     None,
            priority_hint: Priority::High,
        }
    }
}

impl<'a> Default for BeginFrameDesc<'a, frame::Compute> {
    fn default() -> Self {
        Self {
            frame_type:    frame::Compute,
            swapchain:     None,
            priority_hint: Priority::High,
        }
    }
}

impl<'a> Default for BeginFrameDesc<'a, frame::Transfer> {
    fn default() -> Self {
        Self {
            frame_type:    frame::Transfer,
            swapchain:     None,
            priority_hint: Priority::High,
        }
    }
}

impl<'a, T1, T2> Default for BeginFrameDesc<'a, (T1, T2)> 
    where T1: FrameType<'a> + Default,
          T2: FrameType<'a> + Default,
          (T1, T2): FrameType<'a>,
{
    fn default() -> Self {
        Self {
            frame_type:    (T1::default(), T2::default()),
            swapchain:     None,
            priority_hint: Priority::High,
        }
    }
}

impl<'a, T1, T2, T3> Default for BeginFrameDesc<'a, (T1, T2, T3)> 
    where T1: FrameType<'a> + Default,
          T2: FrameType<'a> + Default,
          T3: FrameType<'a> + Default,
          (T1, T2, T3): FrameType<'a>,
{
    fn default() -> Self {
        Self {
            frame_type:    (T1::default(), T2::default(), T3::default()),
            swapchain:     None,
            priority_hint: Priority::High,
        }
    }
}

impl<'a, T1, T2, T3, T4> Default for BeginFrameDesc<'a, (T1, T2, T3, T4)> 
    where T1: FrameType<'a> + Default,
          T2: FrameType<'a> + Default,
          T3: FrameType<'a> + Default,
          T4: FrameType<'a> + Default,
          (T1, T2, T3, T4): FrameType<'a>,
{
    fn default() -> Self {
        Self {
            frame_type:    (T1::default(), T2::default(), T3::default(), T4::default()),
            swapchain:     None,
            priority_hint: Priority::High,
        }
    }
}

impl Default for DrawDesc {
    fn default() -> Self {
        Self {
            shader:        Handle::default(),
            triangles:     0,
            vertex_offset: 0,
            index_offset:  0,
            vertex_buffer: None,
            index_buffer:  None,
        }
    }
}

impl Default for DrawArea {
    fn default() -> Self {
        Self {
            draw_count: 1,
            bounds:     None,
            viewport:   None,
            scissor:    None,
        }
    }
}

impl Default for ColorTarget {
    fn default() -> Self {
        Self {
            load_op:     LoadOp::Clear,
            store_op:    StoreOp::Store,
            next_usage:  TextureLayout::RenderTarget,
            clear_color: Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
            texture:     Default::default(),
        }
    }
}

impl Default for DepthTarget {
    fn default() -> Self {
        Self {
            load_op:          LoadOp::Clear,
            store_op:         StoreOp::Store,
            stencil_load_op:  LoadOp::Clear,
            stencil_store_op: StoreOp::Store,
            next_usage:       TextureLayout::DepthStencil,
            clear_depth:      1.0,
            clear_stencil:    0,
            texture:          Default::default(),
        }
    }
}

impl Default for SubpassDesc {
    fn default() -> Self {
        Self {
            depth_target:  false,
            depth_input:   false,
            color_targets: Vec::new(),
            color_inputs:  Vec::new(),
        }
    }
}

impl Default for SamplerDesc {
    fn default() -> Self {
        Self {
            debug_name:        None,
            mag_filter:        Filter::Linear,
            min_filter:        Filter::Linear,
            wrap_mode:         WrapMode::Repeat,
            compare_op:        None,
            enable_anisotropy: true,
        }
    }
}

impl Default for TextureDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            dimensions: [ 0; 3 ],
            mip_levels: 1,
            format:     ImageFormat::R8G8B8A8Unorm,
            usage:      ImageUsage::Color,
            sampler:    None,
        }
    }
}

impl Default for BufferDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            size:       0,
            usage:      BufferUsage::Vertex,
            location:   MemoryLocation::GpuOnly,
        }
    }
}
