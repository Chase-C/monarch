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

float hash(uint n) {
    n ^= n >> 16;
    n *= 0x7feb352du;
    n ^= n >> 15;
    n *= 0x846ca68bu;
    n ^= n >> 16;
    return float(n >> 8) * (1.0 / 16777216.0);
}
float terrain(vec2 p) {
    return 1.3 * sin(p.x * 0.085) * cos(p.y * 0.075)
         + 0.45 * sin(p.y * 0.19 + p.x * 0.11);
}

const vec2 corners[6] = vec2[](vec2(0, 0), vec2(1, 0), vec2(0, 1),
                              vec2(0, 1), vec2(1, 0), vec2(1, 1));

void main() {
    int id = gl_VertexIndex;
    normal = vec3(0, 1, 0);
    tint = vec3(1);
    blade_height = 0.0;
    if (scene.right_kind.w < 0.5) {
        vec2 p = vec2((id << 1) & 2, id & 2) * 2.0 - 1.0;
        vec3 up = cross(scene.right_kind.xyz, scene.forward_aspect.xyz);
        world = scene.forward_aspect.xyz + tan(radians(55.0) * 0.5)
              * (p.x * scene.forward_aspect.w * scene.right_kind.xyz - p.y * up);
        gl_Position = vec4(p, 1, 1);
        return;
    }
    if (scene.right_kind.w < 1.5) {
        int cell = id / 6;
        vec2 p = (vec2(cell % 100, cell / 100) + corners[id % 6]) - 50.0;
        world = vec3(p.x, terrain(p), p.y);
        float dx = (terrain(p + vec2(0.1, 0)) - terrain(p - vec2(0.1, 0))) / 0.2;
        float dz = (terrain(p + vec2(0, 0.1)) - terrain(p - vec2(0, 0.1))) / 0.2;
        normal = normalize(vec3(-dx, 1, -dz));
        tint = vec3(0.12, 0.16, 0.045);
    } else {
        // Seven tapered ribbon segments per blade; no vertex or instance buffers.
        int blade = id / 42;
        int segment = (id % 42) / 6;
        vec2 corner = corners[id % 6];
        uint seed = uint(blade) * 32u;
        // Scatter over the whole meadow rather than retaining one root per grid cell.
        vec2 root = vec2(hash(seed), hash(seed + 19u)) * 100.0 - 50.0;
        float t = (float(segment) + corner.y) / 7.0;
        float angle = hash(seed + 3u) * 6.283185;
        vec3 side = vec3(cos(angle), 0, sin(angle));
        bool plume = hash(seed + 11u) > 0.87;
        float height = mix(0.65, 1.55, hash(seed + 7u)) + (plume ? 0.7 : 0.0);
        float width = mix(0.025, 0.055, hash(seed + 5u)) * (1.0 - t);
        if (plume && t > 0.55) width += 0.085 * sin((t - 0.55) / 0.45 * 3.141593);
        float time = scene.eye_time.w;
        float wave = sin(dot(root, vec2(0.14, 0.095)) - time * 1.6);
        float gust = 0.5 + 0.5 * sin(dot(root, vec2(0.045, -0.08)) - time * 0.7);
        vec3 bend = vec3(0.28 + 0.32 * wave + 0.48 * gust, 0,
                         0.12 + 0.15 * sin(time * 1.9 + root.x * 0.22));
        bend += side * (0.12 * sin(time * 3.0 + hash(seed + 17u) * 6.283185) * t);
        world = vec3(root.x, terrain(root), root.y) + vec3(0, height * t, 0)
              + bend * t * t + side * (corner.x * 2.0 - 1.0) * width;
        vec3 tangent = vec3(0, height, 0) + 2.0 * t * bend;
        normal = normalize(cross(side, tangent));
        tint = mix(vec3(0.10, 0.19, 0.028), vec3(0.55, 0.57, 0.19), t);
        tint *= mix(0.72, 1.2, hash(seed + 13u));
        if (plume && t > 0.55) tint = mix(vec3(0.61, 0.53, 0.30), vec3(0.93, 0.85, 0.62), t);
        blade_height = t;
    }
    gl_Position = scene.view_projection * vec4(world, 1);
}
