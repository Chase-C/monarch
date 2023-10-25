use crate::{
    backend::MonarchFrame,
    types::{ Shader, Handle, Texture, Rect2D },
};

pub struct DrawDesc {
    pub shader:    Handle<Shader>,
    pub triangles: u32,
}

pub struct Viewport {
    pub bounds:    Rect2D<f32, f32>,
    pub min_depth: f32,
    pub max_depth: f32,
}

pub struct DrawArea {
    pub draw_count: u32,
    pub bounds:     Option<Rect2D<i32, u32>>,
    pub viewport:   Option<Viewport>,
    pub scissor:    Option<Rect2D<i32, u32>>,
}

pub struct RenderPassDesc<'a> {
    pub frame:                    MonarchFrame<'a>,
    pub draw_area:                DrawArea,
    pub color_attachments:        Vec<Handle<Texture>>,
    pub depth_stencil_attachment: Option<Handle<Texture>>,
}

pub trait BackendRenderPass { }
