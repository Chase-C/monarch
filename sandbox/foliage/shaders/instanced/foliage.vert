#version 460
#extension GL_GOOGLE_include_directive : require
#include "foliage_common.glsl"

struct InstanceRecord {
    vec4 root_height;
    vec4 shape;
    vec4 variation;
    uvec4 meta;
};
layout(buffer_reference, scalar, buffer_reference_align = 16) readonly buffer InstanceBuffer {
    InstanceRecord items[];
};
layout(push_constant, scalar) uniform Scene {
    mat4 view_projection;
    vec4 eye_time;
    vec4 forward_aspect;
    vec4 right_kind;
    layout(offset = 112) InstanceBuffer instances;
    layout(offset = 120) CatalogueHeader catalogue;
} scene;

layout(location = 0) out vec3 world;
layout(location = 1) out vec3 normal;
layout(location = 2) out vec3 tint;
layout(location = 3) out float blade_height;

void main() {
    InstanceRecord instance = scene.instances.items[gl_InstanceIndex];
    SpeciesRecord species = scene.catalogue.species.items[instance.meta.x];
    TemplateVertex vertex = scene.catalogue.vertices.items[gl_VertexIndex];
    PlantParameters plant;
    plant.root = instance.root_height.xyz;
    plant.height = instance.root_height.w;
    plant.width = instance.shape.x;
    plant.yaw = instance.shape.y;
    plant.spread = instance.shape.z;
    plant.droop = instance.shape.w;
    plant.phase = instance.variation.x;
    plant.tint_variation = instance.variation.y;
    deform_template_vertex(vertex, plant, species, scene.eye_time.w, world, normal);
    tint = (uint(scene.right_kind.w) & 1u) != 0u
        ? debug_color(instance.meta.y) : natural_tint(species, vertex, plant);
    blade_height = clamp(vertex.deformation.w, 0.0, 1.0);
    gl_Position = scene.view_projection * vec4(world, 1.0);
}
