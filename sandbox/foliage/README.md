# Foliage rendering experiments

One binary with a shared experiment harness and independent rendering techniques:

- **`procedural-task`** (default): compact population fields lowered into GPU work;
  task shaders generate dynamic meshlets without persistent plant-instance buffers.
- **`procedural-direct`**: the same procedural model using CPU-split direct mesh dispatches.
- **`instanced`**: CPU-materialized plants, indexed instancing and vertex-shader deformation.

All three currently use the same population fields, templates, sampler, wind and
shading for controlled comparisons. These are optional shared technique utilities,
not requirements imposed on future methods. This is not an optimized vegetation library.

## Run

```sh
./sandbox/foliage/compile_shaders.sh
cargo run --release -p foliage-prototype -- --technique procedural-task
cargo run --release -p foliage-prototype -- --technique procedural-direct
cargo run --release -p foliage-prototype -- --technique instanced
```

Use `--help` for startup options. Unknown techniques and malformed arguments fail
before window/device creation. Unrelated techniques are selected at startup; only
the two closely related procedural variants can switch live.

Requires `glslc`, a desktop display, and a Vulkan device supporting Monarch's
requirements. The procedural variants additionally require task and mesh shaders;
`instanced` explicitly disables that extension. The shared background uses a
vertex shader. The fixed viewport is 1280×720. Debug builds enable Vulkan validation.
Generated SPIR-V is gitignored and must be rebuilt before Cargo on a fresh checkout
or after shader changes. The compile script builds all technique shaders, even when
only one technique will run.

## Controls

| Key | Action |
| --- | --- |
| WASD / arrows | Move / look |
| Q / E / Left Shift | Lower / raise / move faster |
| Space | Pause wind |
| 1–4 | Add short grass / tall grass / fern / flowers |
| X | Reduce every overlapping species' density |
| [ / ] | Paint existing species toward 2 / 12 plants per m² each |
| - / = | Paint existing species toward 0.6 / 1.5 size multiplier |
| R | Restore the initial population fields |
| C | Toggle frustum culling |
| L | Cycle automatic / near / mid / far detail |
| V | Toggle LOD colors |
| M | Toggle task + mesh / direct mesh within the procedural technique; no effect on instanced |
| Escape | Quit |

Brushes target terrain under the reticle, have a 3m radius and smooth falloff, and
operate once per key press. Species painting adds to—not replaces—the mixture.
Clearing is a falloff-weighted density reduction, not a hard deletion circle.
There is no individual picking/removal or edit persistence.

## Responsibilities and adding a technique

- **`src/main.rs`**: startup argument parsing and entry point.
- **`src/harness/`**: window/input, camera, device/swapchain, background, frame
  lifecycle, submission and asynchronous whole-scene timing.
- **`src/scene/world.rs`**: sparse adaptive quadtree of overlapping species fields.
  No generated plants or GPU allocation.
- **`src/techniques/mod.rs`**: concrete enum dispatch at lifecycle boundaries and
  startup device requirements. No plugin framework or per-plant dynamic dispatch.
- **`src/techniques/procedural_mesh/`**: task/direct pipelines, work uploads and dispatch splitting.
- **`src/techniques/instanced/`**: CPU plant materialization/fine culling, instance and
  indexed indirect buffers, vertex pipeline and draws.
- **`src/techniques/template_scene/`**: optional shared sampler/scheduler (`packing.rs`),
  normalized geometry and GPU catalogue ABI (`templates.rs`), catalogue uploads.
- **`shaders/harness/`**, **`shaders/procedural_mesh/`**, **`shaders/instanced/`**:
  shaders owned by those components. **`shaders/shared/`** contains the current
  template model's sampler/deformation and common scene shading.

To add a method, create a module under `src/techniques/`, add its startup kind and
extension requirements, and wire its constructor, `prepare`, `record`, and `stats`
through the `Technique` enum. Add shaders in their own subdirectory; the compile
script discovers `.vert`, `.frag`, `.mesh` and `.task` files there (extend it if a
new method needs another stage).

`prepare` receives the world, camera, time and common controls plus the resource
manager. It owns its representation, preprocessing and GPU resources. `record`
receives a command buffer **outside a render pass** and color/depth targets with
the background already rendered and synchronized. It may record compute and
multiple passes on the graphics queue; it must manage its internal barriers and
leave shared targets in their attachment layouts. Submission and presentation
remain with the harness. `Targets::load` is just a convenience for a single pass.

Neither `Selection`, `WorkRecord` nor the packed catalogue crosses this interface.
A different technique can consume population fields directly and ignore all of
`template_scene`. The current three-tier LOD/debug controls are comparison settings,
not a mandatory GPU representation. Techniques and their startup resources live
until shutdown; unrelated live switching, multiple queues and a general render
graph are intentionally not implemented.

## Authoring and stable generation

The 100×100m world initially has one authoring leaf with four bilinear species
fields totaling 20 plants/m²: approximately **200,000 plants at full density**.
Each field stores species ID, stable seed, four density samples and four size
samples. Leaves have variable-length contribution lists, not a fixed palette.
Adding species requires a catalogue definition, but not another field in every leaf.
Species IDs are stable catalogue indices; unknown indices are rejected before either
GPU path can dereference them.

Brushes refine intersecting leaves to a bounded authoring resolution (100/128m).
Subdivision restricts the parent's bilinear functions onto its children without
changing their meaning. Neighboring brush samples use the same world-space falloff;
unchanged coarse/fine boundaries retain the original field. Identical uniform
siblings can merge. The catalogue and authoring tree are ordinary concrete data
structures, not extensible trait hierarchies.

Generation uses a **separate 20×20 grid of 5m tiles**. Root identity is the tuple
`(tile, layer seed, candidate index)`, independent of authoring-tree structure.
A hash supplies a fixed random position and activation threshold:

```text
threshold = (candidate index + random fraction) / tile area
present   = threshold < density(root)
```

Each candidate is one fixed equal-density band. Increasing density activates more
candidates without moving survivors. A tile/region density bound determines how
far to evaluate the sequence; there is no 256-slot ceiling. Independent random
roots intentionally form a Poisson-like distribution rather than guaranteed even
spacing. This implementation does not add ecological clumping or root relaxation.

The CPU intersects authoring leaves with generation tiles, restricts the bilinear
fields to each intersection, and emits candidate intervals of at most 32. Half-open
region ownership prevents duplicate plants. Detail selection is based on the fixed
generation tile, so tree refinement does not itself change LOD.

## Procedural GPU work and geometry

An 80-byte work record contains intersection bounds, density and size corners,
tile/layer identity, candidate interval, species and tier. These are **lowered field
and scheduling records**, not plant records. The GPU does not traverse the authoring
quadtree in this implementation. Intersections repeat field samples across candidate
batches; this favors simple access over the smallest possible scheduling buffer.

The immutable catalogue contains:

- 80-byte species definitions (shape/deformation ranges, tint, wind, LOD references,
  conservative deformation bounds).
- 16-byte template ranges.
- 64-byte vertices (position/part ID, normal, attachment pivot, deformation metadata).
- 16-byte local triangle records.

A 32-byte header points to these arrays. The 128-byte push block holds camera/time
state plus work and catalogue addresses. Rust layout assertions and shader
validation protect the ABI; changes to Rust/GLSL records must still be coordinated.

Each task workgroup evaluates up to 32 candidates. Surviving plants are compacted in
stable order and greedily packed under **256-vertex / 256-triangle** output budgets.
Lane zero performs the bounded packing; acceptance is parallel. The payload holds
candidate IDs, contribution offsets and group ranges, not generated geometry.
Task shaders emit zero or more mesh workgroups.

Mesh lanes cooperate over the combined output vertices and primitives, reconstruct
plant parameters, fetch template geometry, deform it, and offset local indices.
Small plants share output groups; a workgroup is not synonymous with a plant.
Currently each task batch uses one species/template/tier, so packing is homogeneous
within that batch. Arbitrary species still overlap spatially. Mixed-template packing
and splitting oversized templates are future extensions; current templates all fit
one output group individually.

Templates provide topology; deterministic height, width, spread, droop, orientation,
tint and wind parameters provide continuous variation. Part-local deformation fixes
attachment pivots, followed by common plant bending. The supplied catalogue is a
small demonstration, not an asset-import pipeline or general botanical modeler.

## Instanced baseline

The CPU uses the same selected fields and deterministic acceptance rules, then
materializes a 64-byte record per accepted, fine-culled plant: root, height, width,
orientation, spread, droop, wind phase, tint variation, species and LOD. Instances
are grouped by species/LOD. A shared index buffer references template vertices;
CPU-authored indexed indirect commands provide hardware instancing through
Monarch's existing API. Zero-instance groups are legal and an empty population
records no vegetation draw.

The vertex shader fetches the instance and template vertex, then calls the same
GLSL deformation and tint functions as the mesh shader. Population generation and
fine culling have moved to the CPU, not disappeared. This initial baseline rebuilds
the CPU instance list every frame, reusing GPU buffers when their contents are
unchanged and replacing them immutably otherwise. CPU caching/pooling is deferred;
CPU frame cost is not representative of an optimized persistent-instance renderer.
CPU/GPU floating-point evaluation can differ slightly, so pixel identity between
instanced and procedural methods is not guaranteed.

## Detail and comparison

Near/mid/far tiers select shared templates and render 100%/50%/12.5% of authored
density. These are nested candidate subsets, not edits to the population. Density
also falls to zero over 100–140m from conservative tile bounds. Tier transitions
are currently discrete—there is no geometric morph or per-plant width/alpha ramp.
Catalogue construction derives conservative bounds from geometry, parameter ranges
and maximum authored size. CPU region bounds and GPU fine culling use those bounds;
validation rejects inconsistent catalogue records before uploading them.

The direct-mesh mode uses the same sampler, templates and deformation. The CPU
splits candidate ranges so every direct mesh workgroup's worst case fits the output
budget. It cannot compact across these smaller groups. This compares two complete
scheduling paths, not just isolated task-shader instructions: work-buffer sizes and
CPU splitting costs differ too.

The title/log reports CPU frame work (including preparation/uploads and waits),
asynchronous whole-scene GPU time, FPS, candidate evaluations, and technique-specific
record counts: **work batches** for procedural methods, **instances** for instancing.
Dynamic bytes cover the current logical work or instance/indirect data, not static
catalogue/index buffers, allocation padding or deferred old allocations. Candidate
evaluations include rejected candidates and repeated enumeration at leaf
intersections; they are **not visible-plant counts**.

GPU time includes the background and final presentation transition, not display
presentation. Use a paused wind, fixed camera and identical LOD/culling settings
when comparing paths. Skip startup/switching warm-up intervals; asynchronous samples
immediately after M may still belong to the previous variant. VSync can cap FPS.
The common background now uses a separate vertex-rendered pass, so timings are not
directly comparable to the old single-pass mesh-background implementation.

## Memory and performance boundaries

- Authoring storage scales with spatial detail and species overlaps, not plant
  count. Template storage scales with catalogue complexity. The procedural methods
  have no persistent per-plant buffers; the instanced baseline intentionally does.
- Work descriptors, task payloads, mesh outputs and fragment work are not free.
  Dense populations still increase scheduling and rendering cost.
- Unchanged work lists reuse the uploaded buffer. Changed lists allocate a new
  immutable buffer; Monarch defers destruction of the old one. A frame-safe upload
  pool is a future optimization, not an unsafe in-place overwrite.
- Refining authoring leaves repeats candidate evaluation for their tile intersections.
  Fine, scattered painting can make this expensive. Hierarchical rejection or GPU
  field lookup is the next step if this dominates.
- Packing is task-local and deliberately simple. Fuller output groups do not prove
  better occupancy, and overdraw/shading can dominate even efficient geometry work.

Deferred: individual edit exceptions, disk persistence, external mesh/material
import, template variants and large-template splitting, mixed-template meshlets,
GPU work enumeration, smooth LOD transitions, distant aggregate proxies and an
optimized/cached instanced baseline. Million-plant performance is not yet established.

## Verification

```sh
./sandbox/foliage/compile_shaders.sh
cargo test -p foliage-prototype
cargo check -p foliage-prototype
find sandbox/foliage/shaders/bin -name '*.spv' -exec spirv-val --target-env vulkan1.2 {} \;
```

Unit tests exercise field restriction/refinement, overlapping authoring, density
statistics and nesting, candidate identity, work ownership, catalogue topology,
packing budgets, startup selection/requirements, and instance counts/indexed draw
ranges, determinism, fine culling, empty input and invalid species.

After this refactor, debug smoke runs of all three startup modes passed population,
density and size brushes, reset, all LOD tiers, culling/debug toggles and procedural
variant switching without Vulkan validation errors. Instanced ran with mesh shaders
disabled. Default-camera screenshots were visually inspected, not asserted
pixel-identical. GPU timing and live rendering remain necessary to evaluate the
execution strategy; these checks are not a controlled release benchmark.
