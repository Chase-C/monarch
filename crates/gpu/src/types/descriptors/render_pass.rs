use crate::types::{
    primitives::{Rgba, Rect2D},
    graphics::{LoadOp, StoreOp, TextureLayout},
    handles::{Handle, Texture},
};

#[derive(Debug, Clone, PartialEq)]
pub struct ColorTarget {
    pub load_op: LoadOp,
    pub store_op: StoreOp,
    pub next_usage: TextureLayout,
    pub clear_color: Rgba<f32>,
    pub texture: Handle<Texture>,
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

#[derive(Debug, Clone, PartialEq)]
pub struct DepthTarget {
    pub load_op: LoadOp,
    pub store_op: StoreOp,
    pub stencil_load_op: LoadOp,
    pub stencil_store_op: StoreOp,
    pub next_usage: TextureLayout,
    pub clear_depth: f32,
    pub clear_stencil: u32,
    pub texture: Handle<Texture>,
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

#[derive(Debug, Clone, PartialEq)]
pub struct SubpassDesc {
    pub depth_target: bool,
    pub depth_input: bool,
    pub color_targets: Vec<usize>,
    pub color_inputs: Vec<usize>,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub bounds: Rect2D<f32, f32>,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawArea {
    pub draw_count: u32,
    pub bounds: Option<Rect2D<i32, u32>>,
    pub viewport: Option<Viewport>,
    pub scissor: Option<Rect2D<i32, u32>>,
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

#[derive(Debug, Clone, PartialEq)]
pub struct PassRendererDesc {
    pub draw_area: DrawArea,
    pub color_attachments: Vec<Handle<Texture>>,
    pub depth_stencil_attachment: Option<Handle<Texture>>,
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