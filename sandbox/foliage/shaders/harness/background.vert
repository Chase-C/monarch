#version 450

layout(push_constant) uniform Scene {
    mat4 view_projection;
    vec4 eye_time;
    vec4 forward_aspect;
    vec4 right_kind;
} scene;

layout(location = 0) out vec3 world;
layout(location = 1) out vec3 normal;
layout(location = 2) out vec3 tint;
layout(location = 3) out float blade_height;

float terrain(vec2 p) {
    return 1.3 * sin(p.x * 0.085) * cos(p.y * 0.075)
         + 0.45 * sin(p.y * 0.19 + p.x * 0.11);
}

void main() {
    uint vertex = uint(gl_VertexIndex);
    blade_height = 0.0;
    if (scene.right_kind.w < 0.5) {
        vec2 p = vec2((vertex << 1) & 2u, vertex & 2u) * 2.0 - 1.0;
        vec3 up = cross(scene.right_kind.xyz, scene.forward_aspect.xyz);
        world = scene.forward_aspect.xyz + tan(radians(55.0) * 0.5)
              * (p.x * scene.forward_aspect.w * scene.right_kind.xyz - p.y * up);
        normal = vec3(0, 1, 0);
        tint = vec3(1);
        gl_Position = vec4(p, 1, 1);
        return;
    }
    uint cell = vertex / 6u;
    const uint corners[6] = uint[](0u, 1u, 2u, 2u, 1u, 3u);
    uint corner = corners[vertex % 6u];
    vec2 p = vec2(cell % 100u, cell / 100u) + vec2(corner % 2u, corner / 2u) - 50.0;
    world = vec3(p.x, terrain(p), p.y);
    float dx = (terrain(p + vec2(0.1, 0)) - terrain(p - vec2(0.1, 0))) / 0.2;
    float dz = (terrain(p + vec2(0, 0.1)) - terrain(p - vec2(0, 0.1))) / 0.2;
    normal = normalize(vec3(-dx, 1, -dz));
    tint = vec3(0.12, 0.16, 0.045);
    gl_Position = scene.view_projection * vec4(world, 1);
}
