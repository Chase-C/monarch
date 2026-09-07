# Wind-swept meadow

A Ghost of Tsushima-inspired silvergrass study: 102,400 procedural grass blades,
cream-colored seed heads, traveling wind gusts, rolling ground, warm backlighting,
and atmospheric mountain silhouettes. No external models or textures are needed.

## Run

From the workspace root, compile the two shaders (requires `glslc`), then run:

```sh
mkdir -p crates/gpu/examples/shaders/bin
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass.vert -o crates/gpu/examples/shaders/bin/grass.vert.spv
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass.frag -o crates/gpu/examples/shaders/bin/grass.frag.spv
cargo run --release -p monarch-gpu --example grass
```

The existing `crates/gpu/compile_shaders.sh` also discovers these GLSL shaders.
Compiled SPIR-V is ignored by git, just like the other examples. The example uses
the same Vulkan device requirements as the other monarch-gpu examples.

## Performance metrics

The window title and log show one-second averages for CPU frame work (including
acquisition, frame-throttle, and submission/presentation waits), GPU scene time,
and FPS. GPU results arrive asynchronously; `n/a` means no completed samples or
unsupported timestamps. GPU time covers the render pass and final presentation
layout transition, not display presentation. It is not an isolated grass timing.

Use release builds, the same camera/window size, and pause wind for comparisons.
Validation is disabled by default in both grass examples; enable it explicitly with
`cargo run -p monarch-gpu --example grass -- --validation` for correctness checks.
VSync can cap FPS and dominate CPU time even when GPU rendering is much faster.
The GPU average includes the latest available samples, not necessarily every frame.

## Controls

- **WASD**: move; **Left Shift**: move faster
- **Arrow keys**: look around
- **Q / E**: lower / raise the camera
- **Space**: pause / resume wind
- **Escape**: quit

The camera stays inside the meadow and above the ground. The window is fixed-size,
matching the other GPU examples.

## Rendering

`grass.vert` constructs terrain and seven-segment tapered ribbons from vertex IDs.
Blade roots are scattered randomly across the meadow, without an underlying grid.
An integer hash keeps positions, orientations, colors, and heights deterministic.
Large traveling
waves and smaller flutter bend the tips quadratically, leaving roots anchored.
Some blades grow taller seed heads. `grass.frag` supplies two-sided diffuse light,
root darkening, approximate light transmission, distance fog, and a procedural sky.

The scene uses a 112-byte push block, no per-frame buffer uploads, and one depth-tested
render pass. Grass is batched to fit the backend's implicit 262,144-entry sequential
index buffer. A depth barrier serializes reuse of the shared depth attachment.

This is a stylized rendering example, not a production foliage system: there is no
shadow map, texture alpha masking, anti-aliasing, LOD, or GPU culling. All blades are
submitted every frame; use a release build for exploration. Meadow dimensions and
segment counts live in `grass.vert` and the draw counts in `grass.rs`; change both
if adjusting density or topology. The CPU camera ground constraint mirrors the
shader's terrain function.
