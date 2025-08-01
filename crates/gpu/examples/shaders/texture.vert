#version 450
#extension GL_ARB_separate_shader_objects : enable
#extension GL_ARB_shading_language_420pack : enable

layout (binding = 0, set = 1) uniform UniformBuffer {
    mat4 mvp_matrix;
} ubo;

layout (location = 0) in vec4 pos;
layout (location = 1) in vec2 uv;

layout (location = 0) out vec2 out_uv;

void main() {
    gl_Position = ubo.mvp_matrix * pos;
    out_uv = uv;
}
