# Terrain laboratory

A standalone Monarch/Vulkan sandbox for smooth, editable voxel terrain. No external art assets are needed: the sky, sun, clouds, and terrain materials are procedural.

## Run

Install `glslc` (shaderc) and a Vulkan driver that meets Monarch GPU's requirements, then from the workspace root:

```sh
cargo run --release -p terrain-prototype
```

Cargo compiles the GLSL shaders automatically. Set `GLSLC=/path/to/glslc` if it isn't on `PATH`. Debug builds work too; release is recommended for CPU meshing.

## Controls

| Input | Action |
| --- | --- |
| Left click | Capture the mouse (first click does not sculpt) |
| Mouse | Look around |
| WASD | Fly forward/backward/left/right |
| Space / Left Ctrl | Fly up/down |
| Left Shift | Move faster |
| Hold left / right mouse | Carve / add material |
| Mouse wheel | Brush radius, 1–8 world units |
| Escape | Release mouse |

The crosshair aims the brush, and a gold ring marks its intersection with the terrain. Brushes target the first density boundary within 32 units, including cavity walls when flying underground. Both mouse buttons together pause sculpting. Focus loss releases capture and clears held input. The title reports loaded candidate chunks (including meshed-empty chunks), pending jobs, and resident triangles.

## Representation

- One-unit voxel spacing, with **16³ cells per chunk** and signed 64-bit chunk coordinates on **all three axes**. There is no configured world boundary or fixed vertical chunk stack.
- Positive density is solid. Deterministic height noise defines the initial ground; the representation itself is volumetric, so editing can create tunnels, cavities, overhangs, and floating material.
- Unedited voxels are implicit. Sparse edited lattice values are stored by their owning chunk, using Euclidean division for negative coordinates. Each shared boundary sample has a single owner.
- Meshing materializes a **19³ sample block**, including the halo needed for central-difference normals. Marching tetrahedra extracts the zero surface. Consistent face diagonals and canonical edge interpolation keep adjacent mesh positions and normals aligned.
- A spherical, smooth-falloff density brush updates samples and invalidates every mesh reading them, including normal halos. GPU meshes are replaced rather than overwritten while in flight.
- A **33³ chunk neighborhood** (radius 16 chunks) follows the camera in X/Y/Z, with a **250-unit draw distance** instead of the original 46 units. Known-solid/empty procedural chunks are skipped using conservative height bounds; nearby edits disable this shortcut. At ground level, 5,445 candidate chunks are scheduled instead of the original 343. Out-of-range meshes are evicted; sparse edits remain in memory and are reapplied when returning.
- Up to **six background workers** generate meshes, leaving one logical CPU available when possible. Each worker has at most one outstanding job/result. Jobs snapshot only nearby edited chunks; GPU uploads stay on the render thread with a 3 ms budget checked between uploads. There is no unbounded mesh-result backlog.
- Edited chunks take priority, followed by missing chunks near-to-far. Request tickets reject results superseded by edits, LOD changes, or eviction. Old resident meshes remain visible until their replacement is ready. Completed meshes are collected before applying the next frame's brush, allowing sustained sculpting to display progress.
- Four LOD levels cluster interior vertices at **1 (original mesh), 2, 4, and 8-unit scales**. Nominal bands are 0–4, 5–8, 9–12, and 13–16 chunks away, measured along the largest chunk-coordinate difference. One-chunk hysteresis reduces repeated rebuilds near thresholds; brush-range chunks always use full detail.
- Every chunk-boundary vertex retains its original position and normal at every LOD, including shared-edge segmentation. Different detail levels therefore meet without skirts or transition gaps. Interior clusters average positions/normals and remove collapsed triangles. Frustum and distance culling avoid drawing chunks outside the view.
- Camera position uses `f64`; vertices and GPU transforms are chunk-local/camera-relative `f32`, avoiding large absolute float positions in shaders.
- Directional sunlight, hemispheric ambient light, slope-based grass/rock colors, and distance fog distinguish terrain shape. Fog reaches the procedural sky color before the residency boundary.

## Deliberate prototype limits

“Unbounded” means no gameplay boundary, not infinite numeric precision: `i64` coordinates and `f64` positions still have finite range/precision. Active mesh memory is bounded; retained edit memory grows with the number of modified samples. Edits are **session-only**, with no save/load or undo yet.

Startup streams asynchronously rather than blocking until the whole region is ready. Initial streaming and fast movement can expose temporarily missing chunks. Large brushes can briefly show stale neighboring meshes until the queue catches up. Upload budgeting is not a hard frame-time guarantee: one upload or a residency update can exceed the budget.

LOD currently simplifies a full-resolution extracted mesh; it reduces GPU triangle counts, not voxel sampling resolution. Preserving full-detail borders costs more triangles than a hierarchical transition-mesh solution. Interior clustering can lose thin features or merge small cavities at distance, and LOD swaps can visibly pop (no geomorphing). There is no indexed vertex deduplication, physics/collision, cast shadows, or ambient occlusion yet. The fly camera can pass through solid terrain.

Tune `DRAW_DISTANCE`, `RADIUS`, and the detail bands in `src/streaming.rs`; keep draw distance below `RADIUS * SIZE` so fog hides the residency edge. The projection and terrain fog derive their distances from `DRAW_DISTANCE`.

## Checks

```sh
cargo test -p terrain-prototype
cargo clippy -p terrain-prototype --all-targets --no-deps -- -D warnings
```

Tests cover negative coordinates, edit retention, immutable local job snapshots, conservative surface bounds, halo invalidation, matching edited seams across all axes and LODs, triangle reduction, finite normals, cavities, ray targeting, distant local geometry, frustum culling, LOD hysteresis, bounded residency/backlogs, and rejection of stale worker results.

Code: `src/terrain.rs` (density/meshing), `src/lod.rs` (boundary-preserving simplification), `src/streaming.rs` (residency/jobs), `src/renderer.rs` (GPU/culling), `src/main.rs` (camera/input), `shaders/` (sky and terrain shading).
