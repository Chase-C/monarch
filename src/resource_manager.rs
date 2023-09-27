use std::sync::Arc;

use crate::types::{
    Handle,
    ShaderDesc, Shader,
    RenderPassDesc, RenderPass,
    RenderPassLayoutDesc, RenderPassLayout,
    BufferDesc, Buffer,
    TextureDesc, Texture,
    TextureUploadDesc,
};

pub trait ResourceManager {
    fn create_shader(
        self: Arc<Self>,
        shader_desc: &ShaderDesc,
    ) -> Handle<Shader>;

    fn create_render_pass_layout(
        self: Arc<Self>,
        render_pass_desc: &RenderPassLayoutDesc,
    ) -> Handle<RenderPassLayout>;

    fn create_render_pass(
        self: Arc<Self>,
        render_pass_desc: &RenderPassDesc,
    ) -> Handle<RenderPass>;

    fn create_buffer(
        self: Arc<Self>,
        buffer_desc: &BufferDesc,
    ) -> Handle<Buffer>;

    fn create_texture(
        self: Arc<Self>,
        texture_desc: &TextureDesc,
    ) -> Handle<Texture>;

    fn upload_texture(
        self: Arc<Self>,
        upload_desc: &TextureUploadDesc,
    );
}
