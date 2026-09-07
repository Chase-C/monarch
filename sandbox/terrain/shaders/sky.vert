#version 460
layout(push_constant) uniform Push { mat4 matrix; vec4 offset; vec4 brush; } pc;
layout(location = 0) out vec3 direction;
void main() {
    vec2 p = vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2) * 2.0 - 1.0;
    vec4 world = pc.matrix * vec4(p, 1.0, 1.0);
    direction = world.xyz / world.w;
    gl_Position = vec4(p, 1.0, 1.0);
}
