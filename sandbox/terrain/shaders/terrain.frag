#version 460
#extension GL_GOOGLE_include_directive : require
#include "common.glsl"
layout(push_constant) uniform Push { mat4 matrix; vec4 offset; vec4 brush; uvec2 vertices; vec2 viewport; vec4 eye; } pc;
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 0) out vec4 color;
void main() {
    vec3 n = normalize(normal);
    if (!gl_FrontFacing) n = -n;
    float grass = smoothstep(0.55, 0.88, n.y);
    vec3 rock = vec3(0.32, 0.28, 0.23);
    vec3 albedo = mix(rock, vec3(0.19, 0.34, 0.09), grass);
    // Chunk-local, periodic detail stays stable as the camera origin moves.
    vec3 local = position + pc.eye.xyz - pc.offset.xyz;
    float detail = sin(local.x * 3.14159265) * sin(local.z * 3.14159265) * sin(local.y * 3.14159265);
    albedo *= 1.0 + 0.09 * detail;
    float sun = max(dot(n, normalize(vec3(0.45, 0.75, 0.3))), 0.0);
    vec3 ambient = mix(vec3(0.17, 0.13, 0.10), vec3(0.38, 0.48, 0.62), n.y * 0.5 + 0.5);
    vec3 lit = albedo * (ambient + vec3(1.6, 1.4, 1.1) * sun);
    if (pc.brush.w > 0.0) {
        float distanceToBrush = length(position - pc.brush.xyz);
        float ring = 1.0 - smoothstep(0.04, 0.14, abs(distanceToBrush - pc.brush.w));
        lit = mix(lit, vec3(1.5, 0.85, 0.2), ring * 0.85);
    }
    float fog = smoothstep(pc.offset.w * 0.72, pc.offset.w, length(position));
    color = vec4(displayColor(mix(lit, sky(position), fog), gl_FragCoord.xy, pc.viewport), 1.0);
}
