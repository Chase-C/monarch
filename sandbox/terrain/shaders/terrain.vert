#version 460
#extension GL_EXT_buffer_reference : require
struct Vertex { vec4 position; vec4 normal; };
layout(buffer_reference, std430, buffer_reference_align = 16) readonly buffer Vertices { Vertex values[]; };
layout(push_constant) uniform Push {
    mat4 matrix;
    vec4 offset;
    vec4 brush;
    Vertices vertices;
    vec2 viewport;
    vec4 eye;
} pc;
layout(location = 0) out vec3 position;
layout(location = 1) out vec3 normal;
void main() {
    Vertex v = pc.vertices.values[gl_VertexIndex];
    vec3 renderPosition = v.position.xyz + pc.offset.xyz;
    position = renderPosition - pc.eye.xyz;
    normal = v.normal.xyz;
    gl_Position = pc.matrix * vec4(renderPosition, 1.0);
}
