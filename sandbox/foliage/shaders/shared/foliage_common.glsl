#ifndef FOLIAGE_COMMON_GLSL
#define FOLIAGE_COMMON_GLSL

#extension GL_EXT_buffer_reference : require
#extension GL_EXT_scalar_block_layout : require

const uint MAX_CANDIDATES = 32u;
const uint MAX_VERTICES = 256u;
const uint MAX_TRIANGLES = 256u;
const float PI = 3.14159265358979323846;

struct WorkRecord {
    vec4 region;
    vec4 field;
    vec4 size;
    uvec4 meta;
    uvec4 control;
};

struct SpeciesRecord {
    vec4 shape;
    vec4 variation;
    vec4 color;
    uvec4 templates;
    vec4 bounds;
};

struct TemplateRecord {
    uvec4 range;
};

struct TemplateVertex {
    vec4 position;
    vec4 normal;
    vec4 pivot;
    vec4 deformation;
};

struct TriangleRecord {
    uvec4 indices;
};

layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer WorkBuffer {
    WorkRecord items[];
};
layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer SpeciesBuffer {
    SpeciesRecord items[];
};
layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer TemplateBuffer {
    TemplateRecord items[];
};
layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer VertexBuffer {
    TemplateVertex items[];
};
layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer TriangleBuffer {
    TriangleRecord items[];
};
layout(buffer_reference, scalar, buffer_reference_align = 8) readonly buffer CatalogueHeader {
    SpeciesBuffer species;
    TemplateBuffer templates;
    VertexBuffer vertices;
    TriangleBuffer triangles;
};

struct TaskPayload {
    uint work_index;
    uint plant_count;
    uint group_count;
    uint candidate[MAX_CANDIDATES];
    uint vertex_offset[MAX_CANDIDATES];
    uint primitive_offset[MAX_CANDIDATES];
    // first contribution, contribution count, total vertices, total triangles
    uvec4 groups[MAX_CANDIDATES];
};

struct PlantParameters {
    vec3 root;
    float height;
    float width;
    float yaw;
    float spread;
    float droop;
    float phase;
    float tint_variation;
};

uint hash_u32(uint n) {
    n ^= n >> 16;
    n *= 0x7feb352du;
    n ^= n >> 15;
    n *= 0x846ca68bu;
    n ^= n >> 16;
    return n;
}

float random_float(uint n) {
    return float(hash_u32(n) >> 8) * (1.0 / 16777216.0);
}

float terrain(vec2 p) {
    return 1.3 * sin(p.x * 0.085) * cos(p.y * 0.075)
         + 0.45 * sin(p.y * 0.19 + p.x * 0.11);
}

vec2 candidate_xz(WorkRecord work, uint candidate, out uint seed) {
    uint tile = work.meta.x;
    seed = hash_u32(tile ^ hash_u32(work.meta.y));
    uint sequence = candidate * 3u;
    vec2 tile_origin = vec2(float(tile % 20u), float(tile / 20u)) * 5.0 - 50.0;
    return tile_origin + vec2(
        random_float(seed ^ sequence),
        random_float(seed ^ (sequence + 1u))) * 5.0;
}

float candidate_threshold(uint seed, uint candidate) {
    uint sequence = candidate * 3u;
    return (float(candidate) + random_float(seed ^ (sequence + 2u))) * (1.0 / 25.0);
}

float bilinear(vec4 corners, vec4 region, vec2 p) {
    vec2 extent = max(region.zw - region.xy, vec2(1e-6));
    vec2 uv = clamp((p - region.xy) / extent, vec2(0.0), vec2(1.0));
    return mix(mix(corners.x, corners.y, uv.x),
               mix(corners.z, corners.w, uv.x), uv.y);
}

bool root_in_region(vec2 root, vec4 region) {
    return all(greaterThanEqual(root, region.xy)) && all(lessThan(root, region.zw));
}

bool candidate_accepted(WorkRecord work, uint candidate) {
    uint seed;
    vec2 root = candidate_xz(work, candidate, seed);
    // Work.field is already multiplied by the CPU-selected LOD density factor.
    return root_in_region(root, work.region)
        && candidate_threshold(seed, candidate) < bilinear(work.field, work.region, root);
}

bool outside_frustum(mat4 view_projection, vec3 center, vec3 extent) {
    mat4 rows = transpose(view_projection);
    vec4 planes[6] = vec4[](rows[3] + rows[0], rows[3] - rows[0],
                            rows[3] + rows[1], rows[3] - rows[1],
                            rows[2], rows[3] - rows[2]);
    for (uint plane = 0u; plane < 6u; ++plane) {
        if (dot(planes[plane], vec4(center, 1.0))
                + dot(abs(planes[plane].xyz), extent) < 0.0) return true;
    }
    return false;
}

PlantParameters reconstruct_plant(WorkRecord work, SpeciesRecord species, uint candidate) {
    uint seed;
    vec2 xz = candidate_xz(work, candidate, seed);
    uint sequence = candidate * 3u;
    float size_scale = bilinear(work.size, work.region, xz);
    float height_random = random_float(seed ^ (sequence + 0x9e3779b9u));
    float width_random = random_float(seed ^ (sequence + 0x85ebca6bu));
    float spread_random = random_float(seed ^ (sequence + 0xc2b2ae35u));
    float droop_random = random_float(seed ^ (sequence + 0x27d4eb2fu));
    PlantParameters plant;
    plant.root = vec3(xz.x, terrain(xz), xz.y);
    plant.height = mix(species.shape.x, species.shape.y, height_random) * size_scale;
    plant.width = mix(species.shape.z, species.shape.w, width_random) * size_scale;
    plant.yaw = random_float(seed ^ (sequence + 0x165667b1u)) * (2.0 * PI);
    plant.spread = mix(species.variation.x, species.variation.y, spread_random);
    plant.droop = mix(species.variation.z, species.variation.w, droop_random);
    plant.phase = random_float(seed ^ (sequence + 0xd3a2646cu)) * (2.0 * PI);
    plant.tint_variation = random_float(seed ^ (sequence + 0xfd7046c5u)) * 2.0 - 1.0;
    return plant;
}

vec3 rotate_horizontal_axis(vec3 value, float azimuth, float angle) {
    vec3 axis = vec3(cos(azimuth), 0.0, sin(azimuth));
    float c = cos(angle);
    float s = sin(angle);
    return value * c + cross(axis, value) * s + axis * dot(axis, value) * (1.0 - c);
}

vec3 rotate_y(vec3 value, float angle) {
    float c = cos(angle);
    float s = sin(angle);
    return vec3(c * value.x + s * value.z, value.y, -s * value.x + c * value.z);
}

bool plant_outside_fine_cull(mat4 view_projection, vec3 eye, SpeciesRecord species, PlantParameters plant) {
    float radius = species.bounds.x;
    vec3 center = plant.root;
    vec3 extent = vec3(radius);
    vec3 outside = max(abs(eye - center) - extent, vec3(0.0));
    return length(outside) > 180.0 || outside_frustum(view_projection, center, extent);
}

// Non-uniform scale and part rotation are followed by an analytic vertical
// shear. Applying the inverse-transpose shear below keeps normals coherent with
// the position deformation rather than merely rotating authored normals.
void deform_template_vertex(
    TemplateVertex vertex,
    PlantParameters plant,
    SpeciesRecord species,
    float time,
    out vec3 position,
    out vec3 normal_value
) {
    vec3 scale = vec3(plant.width, plant.height, plant.width);
    vec3 pivot = vertex.pivot.xyz * scale;
    vec3 local = vertex.position.xyz * scale;
    float droop_angle = plant.droop * vertex.deformation.y;
    local = pivot + rotate_horizontal_axis(local - pivot, vertex.pivot.w, droop_angle);

    vec3 local_normal = normalize(rotate_horizontal_axis(vertex.normal.xyz / scale, vertex.pivot.w, droop_angle));
    vec3 world_local = rotate_y(local, plant.yaw);
    vec3 world_normal = rotate_y(local_normal, plant.yaw);

    // Wind and whole-plant spread are a single global shear after all static
    // part-local transforms, so coincident attachment points cannot separate.
    float wave = sin(dot(plant.root.xz, vec2(0.14, 0.095)) - time * 1.6 + plant.phase);
    float gust = 0.5 + 0.5 * sin(dot(plant.root.xz, vec2(0.045, -0.08)) - time * 0.7 + plant.phase * 0.37);
    vec2 wind = species.color.w * vec2(0.16 + 0.20 * wave + 0.28 * gust,
                                       0.06 + 0.10 * sin(time * 1.9 + plant.root.x * 0.22 + plant.phase));
    vec2 spread_direction = vec2(cos(plant.yaw), -sin(plant.yaw));
    vec2 bend = wind + spread_direction * plant.spread;
    world_local.xz += bend * (world_local.y * world_local.y / plant.height);

    vec2 shear = 2.0 * bend * world_local.y / plant.height;
    world_normal.y -= dot(shear, world_normal.xz);
    position = plant.root + world_local;
    normal_value = normalize(world_normal);
}

vec3 debug_color(uint tier) {
    if (tier == 0u) return vec3(0.08, 0.82, 0.12);
    if (tier == 1u) return vec3(1.0, 0.56, 0.03);
    return vec3(0.90, 0.08, 0.035);
}

vec3 natural_tint(SpeciesRecord species, TemplateVertex vertex, PlantParameters plant) {
    vec3 color_value = vertex.deformation.z <= -0.75
        ? vec3(0.12, 0.36, 0.055)
        : species.color.rgb;
    float variation = plant.tint_variation * 0.10 + vertex.deformation.z * 0.12;
    return color_value * (1.0 + variation);
}

#endif
