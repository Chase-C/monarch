use crate::{
    allocate::types::MemoryLocation,
    types::{ compound_types::*, primitive_types::* },
};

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
