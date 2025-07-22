#version 450
#extension GL_ARB_separate_shader_objects : enable

out gl_PerVertex {
    vec4 gl_Position;
};

layout(location = 0) out vec3 fragColor;

struct Vertex {
    vec2 position;
    vec3 color;
    float padding; // For proper alignment
};

layout(set = 0, binding = 0, std430) restrict readonly buffer VertexBuffer {
    Vertex vertices[];
};

void main() {
    Vertex vertex = vertices[gl_VertexIndex];
    gl_Position = vec4(vertex.position, 0.0, 1.0);
    fragColor = vertex.color;
}