use crate::types::{ Shader, Handle };

pub struct DrawDesc {
    shader:    Handle<Shader>,
    triangles: u32,
}

pub struct DrawArea {
    draw_count: u32,
}

pub trait BackendRenderPass { }
