# Mesh-shader wind-swept meadow

An optimized mesh-shader version of `grass`, with 102,400 procedural blades.
All optimizations are always enabled; there are no command-line options, shader
variants, shared-memory fallback, or task/amplification shader. The original
vertex-shader example is unchanged.

## Build and run

From the workspace root, using `glslc` with EXT mesh shader support:

```sh
mkdir -p crates/gpu/examples/shaders/bin
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass_mesh.mesh -o crates/gpu/examples/shaders/bin/grass_mesh.mesh.spv
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass.frag -o crates/gpu/examples/shaders/bin/grass.frag.spv
cargo run --release -p monarch-gpu --example grass_mesh
```

The existing `crates/gpu/compile_shaders.sh` also compiles these shaders. SPIR-V is
ignored by git and must be generated before building on a fresh checkout.

Requires `VK_EXT_mesh_shader` and BASIC + SHUFFLE subgroup operations supported in
the mesh stage. The current Monarch API does not query that optional subgroup
capability; this example requires compatible hardware/drivers. Subgroup size is
not fixed at 32. Debug builds enable Vulkan validation; release builds disable it
for performance measurement.

## Rendering

A single mesh shader renders the sky, terrain, and grass in three draws:

| Draw | Workgroups | Output per workgroup |
| --- | ---: | --- |
| Sky | 1 | 3 vertices, 1 triangle |
| Terrain | 1,250 | 32 vertices, 16 triangles (8 cells) |
| Grass | 12,800 | 128 vertices, 112 triangles (8 blades), or zero if culled |

Each workgroup has 32 invocations. Terrain batching uses all lanes. Grass lanes
evaluate each ribbon height once and emit both sides, sharing bend, width, normal,
and color calculations. Blade-wide properties are computed by producer lanes and
shared through subgroup shuffle, with no shared-memory buffer or workgroup barrier.
Subgroups smaller than eight process the eight blades in multiple batches through
the same algorithm.

Grass is scattered randomly within 400 five-meter patches, each containing 256
blades. Eight-blade groups never cross patch boundaries. Before generating blades,
each group tests its patch AABB against six Vulkan frustum planes. Bounds include
terrain height, the tallest seed heads, and maximum wind/width displacement; update
these bounds if blade motion changes. Rejected groups still launch but emit no
geometry. There is no occlusion culling or LOD.

The mesh and fragment stages share the original 112-byte scene push block.
`grass.frag` is shared with the vertex-shader example. No per-blade CPU buffers or
uploads are needed.

## Controls and timing

**WASD** moves, **Left Shift** moves faster, **arrows** look, **Q/E** lowers/raises
the camera, **Space** pauses/resumes wind, **Escape** quits. Wind starts running.

The title and log show one-second averages for CPU frame work (including waits),
asynchronous GPU scene time, and FPS. GPU time covers the render pass and final
presentation layout transition, not display presentation. Compare release builds
at the same resolution and camera; VSync may cap FPS. The mesh example's spatial
placement differs from the vertex example, so image/overdraw differences also
contribute to whole-scene timing.

```sh
cargo test -p monarch-gpu --example grass_mesh
```

Tests cover push-block layout, paired-vertex coverage and shuffle-source mapping
across subgroup sizes, triangle bounds, and patch/group alignment.
