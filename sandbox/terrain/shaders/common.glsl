vec3 sky(vec3 direction) {
    vec3 d = normalize(direction);
    vec3 sun = normalize(vec3(0.45, 0.75, 0.3));
    float height = max(d.y, 0.0);
    vec3 color = mix(vec3(0.68, 0.79, 0.86), vec3(0.12, 0.34, 0.65), pow(height, 0.45));
    float light = max(dot(d, sun), 0.0);
    color += vec3(1.0, 0.73, 0.36) * (0.22 * pow(light, 24.0) + 3.0 * smoothstep(0.9993, 0.9998, light));
    if (d.y > 0.02) {
        vec2 p = d.xz / (d.y + 0.12);
        float cloud = sin(p.x * 3.2 + sin(p.y * 2.0)) * sin(p.y * 4.1 + sin(p.x));
        color = mix(color, vec3(0.94, 0.94, 0.9), smoothstep(0.35, 0.8, cloud) * smoothstep(0.02, 0.3, d.y) * 0.55);
    }
    return color;
}
vec3 displayColor(vec3 linearColor, vec2 pixel, vec2 viewport) {
    vec3 mapped = linearColor / (linearColor + vec3(1.0));
    vec2 center = abs(pixel - viewport * 0.5);
    float crosshair = float(min(center.x, center.y) < 1.0 && max(center.x, center.y) < 5.0);
    return mix(mapped, vec3(0.9), crosshair);
}
