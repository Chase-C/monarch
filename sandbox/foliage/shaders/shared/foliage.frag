#version 450

layout(push_constant) uniform Scene {
    mat4 view_projection;
    vec4 eye_time;
    vec4 forward_aspect;
    vec4 right_kind;
} scene;
layout(location = 0) in vec3 world;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 tint;
layout(location = 3) in float blade_height;
layout(location = 0) out vec4 color;

const vec3 sun = normalize(vec3(-0.6, 0.32, -0.7));
vec3 sky(vec3 ray) {
    float glow = pow(max(dot(ray, sun), 0.0), 12.0);
    vec3 result = mix(vec3(0.78, 0.73, 0.57), vec3(0.24, 0.43, 0.55),
                      pow(max(ray.y, 0.0), 0.45));
    result += vec3(0.5, 0.29, 0.09) * glow;
    result += vec3(2.5, 1.9, 1.0) * smoothstep(0.9993, 0.9997, dot(ray, sun));
    // Layered distant silhouettes hide the finite meadow boundary.
    float azimuth = atan(ray.x, -ray.z);
    for (int i = 0; i < 3; ++i) {
        float f = float(i);
        float ridge = 0.025 + 0.016 * f + 0.022 * sin(azimuth * (7.0 + f) + f * 4.0)
                    + 0.012 * sin(azimuth * 19.0 + f);
        result = mix(result, mix(vec3(0.43, 0.49, 0.46), vec3(0.24, 0.32, 0.29), f / 2.0),
                     1.0 - smoothstep(ridge - 0.002, ridge + 0.002, ray.y));
    }
    return result;
}

vec3 shade_scene() {
    if (scene.right_kind.w < 0.5) return sky(normalize(world));

    vec3 view = normalize(scene.eye_time.xyz - world);
    vec3 n = normalize(normal);
    if (!gl_FrontFacing) n = -n;
    float diffuse = max(dot(n, sun), 0.0);
    float transmission = pow(max(dot(-view, sun), 0.0), 4.0) * (0.3 + 0.7 * blade_height);
    float occlusion = scene.right_kind.w > 1.5 ? mix(0.35, 1.0, blade_height) : 1.0;
    vec3 lit = tint * (vec3(0.38, 0.47, 0.49) + vec3(1.0, 0.83, 0.50) * diffuse) * occlusion;
    if (scene.right_kind.w > 1.5) lit += tint * vec3(1.0, 0.78, 0.38) * transmission * 1.4;
    float distance_to_eye = length(world - scene.eye_time.xyz);
    float fog = 1.0 - exp(-pow(distance_to_eye * 0.018, 2.0));
    return mix(lit, sky(normalize(world - scene.eye_time.xyz)), fog);
}

void main() {
    vec3 result = shade_scene();
    vec2 crosshair = abs(gl_FragCoord.xy - vec2(640.0, 360.0));
    if ((crosshair.x <= 1.0 && crosshair.y <= 5.0)
            || (crosshair.y <= 1.0 && crosshair.x <= 5.0)) {
        result = vec3(1.0) - result * 0.45;
    }
    color = vec4(result, 1.0);
}
