# Task-shader meadow

`grass_task` extends the procedural meadow in `grass_mesh` with task-stage patch
culling, geometry LOD, and density LOD. Placement, blade identities, wind, lighting,
and camera defaults are unchanged. The original examples are not modified.

## Build and run

From the workspace root, with `glslc` supporting EXT task/mesh shaders:

```sh
mkdir -p crates/gpu/examples/shaders/bin
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass_task.task -o crates/gpu/examples/shaders/bin/grass_task.task.spv
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass_task.mesh -o crates/gpu/examples/shaders/bin/grass_task.mesh.spv
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass_mesh.mesh -o crates/gpu/examples/shaders/bin/grass_mesh.mesh.spv
glslc --target-spv=spv1.4 crates/gpu/examples/shaders/grass.frag -o crates/gpu/examples/shaders/bin/grass.frag.spv
cargo run --release -p monarch-gpu --example grass_task
```

`crates/gpu/compile_shaders.sh` also discovers these shaders. Compiled SPIR-V is
ignored by git and must be generated before building on a fresh checkout.

Requires `VK_EXT_mesh_shader`, both `taskShader` and `meshShader`, and the existing
Monarch Vulkan device requirements. Monarch enables both shader features when mesh
shaders are required, although device enumeration currently reports mesh support
based on `meshShader` alone; device creation can fail on mesh-only hardware.

Each task workgroup has 32 invocations, a 24-byte payload, and emits at most 32 mesh
workgroups. Each mesh workgroup has 32 invocations and emits at most 128 vertices
and 112 triangles. These counts fit the extension's minimum required limits.
Grass uses workgroup shared memory, not subgroup shuffles. The reused mesh-only
sky/terrain shader still declares BASIC and SHUFFLE subgroup capabilities, so the
same mesh-stage subgroup requirement as `grass_mesh` applies. Scene push constants
occupy 128 bytes; the first 112 bytes match the existing shaders.

## Work distribution

Sky and terrain use the existing mesh-only pipeline. Grass uses a separate
task → mesh → fragment pipeline and one draw of 400 task workgroups:

1. Invocation zero tests its five-meter patch against the six Vulkan frustum planes.
   The AABB includes terrain height, maximum blade/plume height, wind, and width.
   Keep these bounds synchronized with any changes to blade generation.
2. The task shader estimates a 1.55-meter blade's projected height using the nearest
   view depth of the expanded AABB and the viewport/FOV projection scale.
3. It chooses ribbon detail and a surviving prefix of the patch's 256 blade ranks.
4. After a workgroup barrier, the task group emits only the required mesh groups,
   or zero for a rejected patch. Each child handles up to eight blades. No global
   compaction buffer, CPU per-blade uploads, or indirect dispatch is needed.

Unlike `grass_mesh`, rejected patches do not launch mesh work, and patch culling
is evaluated once rather than once for each of the patch's 32 mesh groups.

## LOD and transitions

| Tier | Estimated blade height | Ribbon segments | Debug color |
| --- | --- | --- | --- |
| Near | At least 32 pixels | 7 | Green |
| Mid | 12–32 pixels | 3 | Amber |
| Far | Below 12 pixels | 1 | Red |

New geometry unfolds from duplicated coarse sample positions over 12–18 and
32–44 pixel transition bands. At the tier boundary, extra triangles are degenerate;
blade roots, tips, procedural identities, and wind phase remain stable. There is
no persistent history or frame-random dithering.

Automatic density varies smoothly from 12.5% to 100% over 8–40 pixels. An odd affine
permutation of local blade IDs creates unique, nested subsets without sorting or
correlating density selection with the random appearance seeds. New blades ramp
up their width over eight rank slots. At full density, widths recover exactly to
the original values. Sparse grass receives a width multiplier of
`min(3, 1 / sqrt(LOD density))`: 1× at full density, approximately 1.41× at half
density, and 2.83× at one-eighth density. This partially restores coverage without
turning distant blades into very broad ribbons. The multiplier is computed before
distance fading, so it does not counteract the fade-out. Horizontal culling padding
is expanded to two meters to include the wider ribbons and seed heads.

In automatic mode with culling enabled, density also fades out from 100 to 140
meters, measured from the camera to the nearest point of the expanded patch AABB.
Constants live in `grass_task.task`; there is no extra configuration system.

## Controls

- **WASD**, **Left Shift**, **arrows**, **Q/E**: move, accelerate, look, change height.
- **Space**: pause/resume wind.
- **C**: toggle frustum and distance culling. Automatic density/geometry LOD remains active.
- **L**: cycle automatic → forced near → forced mid → forced far → automatic.
  Forced tiers use 100%, 50%, and 12.5% density, respectively, disable geometry
  morphing and distance fade, and retain frustum culling if enabled.
- **V**: toggle LOD colors (still shaded by the existing fragment shader).
- **Escape**: quit.

Changes to culling, LOD mode, and colors are logged. Defaults are automatic LOD,
culling enabled, colors disabled, and wind running.

## Verification and performance

```sh
cargo check -p monarch-gpu --example grass_task
spirv-val --target-env vulkan1.2 crates/gpu/examples/shaders/bin/grass_task.task.spv
spirv-val --target-env vulkan1.2 crates/gpu/examples/shaders/bin/grass_task.mesh.spv
```

For an image comparison with `grass_mesh`, pause wind at the same time, force near
LOD, disable culling and colors, and match camera and resolution. Every original
blade is generated, though the permutation changes submission order. To inspect
transitions, move slowly with wind paused and toggle debug colors; check silhouettes
at patch edges and screen edges with wind running as well.

The title/log show asynchronous **whole-scene** GPU timing and CPU frame time
including waits, using the existing timing helper. Compare release builds at the
same camera and resolution. Task overhead, shared-memory blade generation, geometry
reduction, and changed overdraw all contribute; this is not an isolated measurement
of task-stage cost. VSync can cap FPS. No speedup is assumed.

A debug smoke run on Intel LNL/Mesa completed without Vulkan validation errors.
Interactive visual checks and controlled performance comparisons are still needed.

## Follow-ups

Frozen culling-camera inspection, grass-only timestamps/counters, tighter patch
bounds, and depth-pyramid occlusion culling are not implemented. Occlusion culling
would require additional passes and synchronization and is intentionally separate
from this example's initial task-shader/LOD demonstration.
