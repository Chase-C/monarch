#version 460
#extension GL_GOOGLE_include_directive : require
#include "common.glsl"
layout(push_constant) uniform Push { mat4 matrix; vec4 offset; vec4 brush; uvec2 vertices; vec2 viewport; } pc;
layout(location = 0) in vec3 direction;
layout(location = 0) out vec4 color;
void main() {
    color = vec4(displayColor(sky(direction), gl_FragCoord.xy, pc.viewport), 1.0);
}
