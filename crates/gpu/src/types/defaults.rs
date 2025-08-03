use crate::{
    Swapchain,
    allocate::types::MemoryLocation,
    types::{compound::*, primitives::*, resources::*},
};

impl Default for ShaderDesc {
    fn default() -> Self {
        Self::Graphics {
            debug_name: None,
            vertex_shader: ShaderEntry::default(),
            fragment_shader: ShaderEntry::default(),
            bind_groups: Vec::new(),
            graphics_state: GraphicsStateDesc::default(),
        }
    }
}

impl Default for ShaderEntry {
    fn default() -> Self {
        Self {
            byte_code: Vec::new(),
            entry_point: "main".to_string(),
        }
    }
}

impl Default for GraphicsStateDesc {
    fn default() -> Self {
        Self {
            depth_test: None,
            stencil_test: None,
            blend_state: None,
            primitive_topology: PrimitiveTopology::TriangleList,
            enable_cull: false,
            front_face: FrontFace::Clockwise,
            line_width: 1.0,
            polygon_mode: PolygonMode::Fill,
            buffer_bindings: Vec::new(),
            color_formats: Vec::new(),
            depth_stencil_format: None,
        }
    }
}

impl Default for PassRendererDesc {
    fn default() -> Self {
        Self {
            draw_area: DrawArea::default(),
            color_attachments: Vec::new(),
            depth_stencil_attachment: None,
        }
    }
}

impl<T> Default for BeginFrameDesc<T>
where
    T: Swapchain,
{
    fn default() -> Self {
        Self { swapchain: None }
    }
}

impl Default for DrawDesc {
    fn default() -> Self {
        Self::Graphics {
            shader: Handle::default(),
            triangles: 0,
            vertex_offset: 0,
            index_offset: 0,
            vertex_buffer: None,
            index_buffer: None,
            bind_groups: Vec::new(),
        }
    }
}

impl Default for ComputeDispatchDesc {
    fn default() -> Self {
        Self {
            shader: Handle::default(),
            workgroups: [1, 1, 1],
            bind_groups: Vec::new(),
        }
    }
}

impl Default for DrawArea {
    fn default() -> Self {
        Self {
            draw_count: 1,
            bounds: None,
            viewport: None,
            scissor: None,
        }
    }
}

impl Default for ColorTarget {
    fn default() -> Self {
        Self {
            load_op: LoadOp::Clear,
            store_op: StoreOp::Store,
            next_usage: TextureLayout::RenderTarget,
            clear_color: Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            texture: Default::default(),
        }
    }
}

impl Default for DepthTarget {
    fn default() -> Self {
        Self {
            load_op: LoadOp::Clear,
            store_op: StoreOp::Store,
            stencil_load_op: LoadOp::Clear,
            stencil_store_op: StoreOp::Store,
            next_usage: TextureLayout::DepthStencil,
            clear_depth: 1.0,
            clear_stencil: 0,
            texture: Default::default(),
        }
    }
}

impl Default for SubpassDesc {
    fn default() -> Self {
        Self {
            depth_target: false,
            depth_input: false,
            color_targets: Vec::new(),
            color_inputs: Vec::new(),
        }
    }
}

impl Default for SamplerDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            mag_filter: Filter::Linear,
            min_filter: Filter::Linear,
            wrap_mode: WrapMode::Repeat,
            compare_op: None,
            enable_anisotropy: true,
        }
    }
}

impl Default for TextureDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            dimensions: [0; 3],
            mip_levels: 1,
            format: ImageFormat::R8G8B8A8Unorm,
            usage: ImageUsage::Color,
            sampler: None,
        }
    }
}

impl Default for BufferDesc {
    fn default() -> Self {
        Self {
            debug_name: None,
            size: 0,
            usage: BufferUsage::Vertex,
            location: MemoryLocation::GpuOnly,
        }
    }
}

impl Default for BarrierDesc {
    fn default() -> Self {
        Self {
            barrier_type: BarrierType::Global,
            src_dependency: None,
            dst_dependency: None,
            semaphore: None,
        }
    }
}

impl Default for OptionalExtensions {
    fn default() -> Self {
        Self {
            mesh_shaders: ExtensionPreference::Optional,
        }
    }
}

impl Default for DeviceCreateDesc {
    fn default() -> Self {
        Self {
            device_id: 0,
            dispatcher_descs: Vec::new(),
            optional_extensions: OptionalExtensions::default(),
        }
    }
}
