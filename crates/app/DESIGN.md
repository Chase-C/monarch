# monarch-app Design

## Purpose

`monarch-app` is the application framework crate for Monarch. It
eliminates per-app boilerplate for window creation, GPU initialization,
input handling, and event loop management, providing a simple
trait-based entry point for building applications on top of the
Monarch stack.

As Monarch grows to include subsystems like audio, physics, and task
scheduling, `monarch-app` serves as the integration point — each
subsystem's setup folds into `AppContext` behind feature flags, so
applications gain new capabilities without accumulating init
boilerplate.

## Design Goals

- **Simple default path**: A new app should require implementing a
  trait and calling `run()`. No 150-line init-in-a-callback
  function (a common winit pain point).
- **Escape hatch**: Users who need custom loop ordering or non-winit
  windowing can use `monarch-gpu` directly. `monarch-app` is a
  convenience, not a cage.
- **Subsystem-ready**: The architecture should accommodate future
  subsystems (audio, physics, tasks) via feature-gated optional
  dependencies and `AppContext` fields.
- **Non-opinionated rendering**: The crate handles GPU bootstrap but
  does not own cameras, scenes, materials, render passes, depth
  buffers, or frame presentation. The user controls all per-frame
  GPU interaction.
- **Declarative GPU setup**: Dispatcher topology is declared via
  a derive macro on the user's struct; all other GPU settings are
  plain data in `GpuConfig` on `AppDesc`. The framework passes
  both to `gpu::initialize()`.
- **Single window**: v1 supports one window per application.
  Multi-window (e.g., debug/inspector panels) is out of scope.
  Users needing multiple windows should manage additional windows
  via the windowing library directly.
- **Backend-agnostic**: The core framework (App trait, contexts,
  frame logic) is decoupled from any specific windowing library.
  Backend-specific code (event loop driver, window creation, event
  translation) lives behind feature flags.

## Core API

### The `App` trait

```rust
trait App {
    type Gpu: gpu::GpuState;

    fn init(ctx: &mut AppContext<Self::Gpu>) -> anyhow::Result<Self>;
    fn update(&mut self, ctx: &mut AppContext<Self::Gpu>, dt: f32) -> anyhow::Result<()>;
    fn resize(
        &mut self,
        ctx: &mut AppContext<Self::Gpu>,
        width: u32,
        height: u32,
    ) -> anyhow::Result<()> { Ok(()) }
    fn focused(&mut self, ctx: &mut AppContext<Self::Gpu>, focused: bool) -> anyhow::Result<()> { Ok(()) }
    /// Called on graceful exit (request_exit or Err from update).
    /// The GPU is idle when this is called — resources can be
    /// safely destroyed. Not called on panic (Drop handles that).
    /// Errors are logged by the framework but not propagated —
    /// the process is exiting regardless. Must not panic —
    /// panicking here during error-driven shutdown causes a
    /// double-panic abort.
    fn shutdown(&mut self, ctx: &mut AppContext<Self::Gpu>) -> anyhow::Result<()> { Ok(()) }
}
```

`type Gpu` is the user's `GpuState`-derived struct (from
`monarch-gpu-macros`). `GpuState` has an associated `type Api:
gpu::Api`, so only one generic parameter is needed throughout —
the API type is derived from `G::Api`. The framework passes `G`
to `gpu::initialize()`, which calls `G::gpu_descs()` and
`G::select_variant()` to determine dispatcher topology, then
`G::from_dispatchers()` to build the typed state. See
`crates/gpu/DESIGN.md` for the full `GpuState` trait reference.
(This requires adding `type Api` to the `GpuState` trait in
`monarch-gpu`.)

`init` and `update` return `anyhow::Result` so runtime failures
(missing assets, shader compilation, GPU allocation, device lost)
produce errors rather than panics, consistent with the project
principle that panics are for bugs, not runtime failures. `anyhow`
is appropriate here because `App` methods are application-level
code, not library boundaries — callers don't need to match on
specific error variants, they need a diagnostic message and a
backtrace. The error propagates through `FrameDriver` to the
`run()` caller.

`update` is the single per-frame callback. The user handles all
logic here — input, game state, resource creation, command buffer
recording, rendering, presentation, and submission. `AppContext`
provides everything needed: input state, GPU state (dispatchers,
resource manager, swapchain), and subsystem accessors. If `update`
returns `Err`, the framework calls `App::shutdown()`, then
propagates the error through `run()`. For intentional non-error
exit, use `ctx.request_exit()` instead.

`focused` is called when the window gains or loses focus. Apps can
use this to pause rendering, mute audio, or release input grabs.

All lifecycle callbacks except `init` and `update` have default
no-op implementations.

`suspended`/`resumed` callbacks for mobile backgrounding and
Wayland compositor suspend are deferred — they can be added as
default-impl methods without breaking existing `App`
implementations.

### `AppContext`

Owned by the framework, passed to the user's `App` methods.
All fields are private — subsystems are accessed through a
uniform accessor pattern.

```rust
struct AppContext<G: gpu::GpuState> {
    gpu_ctx: gpu::GpuContext<G>,
    input_state: InputState,
    exit_requested: bool,
    cursor_captured: bool,
    minimized: bool,
    #[cfg(feature = "audio")]
    audio_engine: AudioEngine,
    // Future subsystems follow the same pattern:
    // #[cfg(feature = "physics")]
    // physics_engine: PhysicsEngine,
}
```

All subsystem fields are concrete types, not `Option<T>`. If a
feature is enabled, the framework initializes that subsystem
before `App::init()` runs — a missing subsystem is a framework
bug (panic), not a user-facing error. If a feature is disabled,
the field, its accessor methods, and its `AppContextParts` field
are all removed via `#[cfg]`.

`AppContext` does not contain a `Window` type — window management
is backend-specific. Other window operations (e.g., setting the
title at runtime) are out of scope for v1; users who need them
should use the windowing library directly.

The user is responsible for all per-frame GPU interaction:
swapchain image acquisition, command buffer recording, submission,
and presentation. The framework does not wrap `update()` with
acquire/present calls. Dispatchers are accessed by name through
the user's `GpuState` struct (`ctx.gpu().state.graphics`,
`ctx.gpu().state.transfer`, etc.).

**Note**: `GpuContext`'s dispatcher field is named `state` (not
`gpu`) to avoid the awkward double-`gpu` in
`ctx.gpu().gpu.main`. Access reads as
`ctx.gpu().state.main`, `ctx.gpu().resource_manager`, etc.

#### Subsystem accessors

Every subsystem — GPU, input, audio, and any future additions —
follows the same accessor pattern: `subsystem()` for shared
access, `subsystem_mut()` for exclusive access.

```rust
// GPU and input — always available
impl<G: gpu::GpuState> AppContext<G> {
    pub fn gpu(&self) -> &gpu::GpuContext<G> { &self.gpu_ctx }
    pub fn gpu_mut(&mut self) -> &mut gpu::GpuContext<G> {
        &mut self.gpu_ctx
    }
    pub fn input(&self) -> &InputState { &self.input_state }
    pub fn input_mut(&mut self) -> &mut InputState {
        &mut self.input_state
    }
}

// Audio — feature-gated
#[cfg(feature = "audio")]
impl<G: gpu::GpuState> AppContext<G> {
    pub fn audio(&self) -> &AudioEngine { &self.audio_engine }
    pub fn audio_mut(&mut self) -> &mut AudioEngine {
        &mut self.audio_engine
    }
}
```

Accessing a subsystem whose feature is disabled is a compile
error, not a runtime panic. The accessor API surface is stable
— adding or removing an accessor is a breaking change.

#### Exit request

```rust
impl<G: gpu::GpuState> AppContext<G> {
    /// Request graceful application exit after the current frame.
    /// The backend checks this flag after `update()` returns,
    /// calls `App::shutdown()`, and breaks the event loop.
    pub fn request_exit(&mut self);
    pub fn exit_requested(&self) -> bool;
}
```

`request_exit()` is for intentional, non-error shutdown (e.g., the
user pressed Escape). For error-driven exit, return `Err` from
`update()`.

#### Cursor capture

```rust
impl<G: gpu::GpuState> AppContext<G> {
    /// Request cursor capture (grabbed + hidden) or release.
    /// The backend enforces this on the next event loop iteration.
    pub fn set_cursor_captured(&mut self, captured: bool);
    pub fn is_cursor_captured(&self) -> bool;
}
```

Internally, `AppContext` stores the capture intent. The backend
reads it each frame and calls the appropriate platform API
(e.g., `window.set_cursor_grab()` + `window.set_cursor_visible()`
for winit). This keeps windowing types out of `AppContext` while
giving apps a concrete, backend-agnostic API.

#### Swapchain configuration

```rust
impl<G: gpu::GpuState> AppContext<G> {
    /// Update the swapchain configuration (e.g., toggle vsync).
    /// Takes effect on the next frame — the framework recreates
    /// the swapchain before the next `update()` call.
    pub fn set_swapchain_config(&mut self, config: gpu::SwapchainConfig);
}
```

This allows runtime changes like toggling present mode from a
settings menu. Internally, `AppContext` stores the new config in
a `pending_swapchain_config: Option<SwapchainConfig>` field.
`FrameDriver` also stores a `swapchain_config: SwapchainConfig`
field — the **current** active config. Before each `tick()`,
`FrameDriver` checks the pending field: if `Some`, it takes the
value, updates `self.swapchain_config`, waits for GPU idle, and
recreates the swapchain with the new config. `handle_resize`
always reads `self.swapchain_config` (which may have just been
updated from pending), so resize after a config change uses the
new settings. If both a config change and resize happen in the
same frame, the config is applied first, then resize uses the
updated config — only one recreation occurs.

#### Split borrows with `parts_mut()`

Individual `_mut()` accessors borrow all of `AppContext`
exclusively, so `ctx.gpu_mut()` and `ctx.input()` cannot be
held simultaneously. When multiple subsystems need mutable
access in the same scope, use `parts_mut()`:

```rust
pub struct AppContextParts<'a, G: gpu::GpuState> {
    pub gpu: &'a mut gpu::GpuContext<G>,
    pub input: &'a mut InputState,
    cursor_captured: &'a mut bool,
    #[cfg(feature = "audio")]
    pub audio: &'a mut AudioEngine,
}

impl<G: gpu::GpuState> AppContextParts<'_, G> {
    pub fn set_cursor_captured(&mut self, captured: bool) {
        *self.cursor_captured = captured;
    }
    pub fn is_cursor_captured(&self) -> bool {
        *self.cursor_captured
    }
}

impl<G: gpu::GpuState> AppContext<G> {
    pub fn parts_mut(&mut self) -> AppContextParts<'_, G> {
        AppContextParts {
            gpu: &mut self.gpu_ctx,
            input: &mut self.input_state,
            cursor_captured: &mut self.cursor_captured,
            #[cfg(feature = "audio")]
            audio: &mut self.audio_engine,
        }
    }
}
```

`parts_mut()` borrows `&mut self` once and returns a struct of
disjoint mutable references. The borrow checker is satisfied
because each reference points to a separate field. Usage:

```rust
let p = ctx.parts_mut();
if p.input.is_key_pressed(KeyCode::W) {
    camera.move_forward(dt);
}
let cmd = p.gpu.state.main.begin_command_buffer()?;
```

`AppContextParts` subsystem fields are public and follow the
same feature-gating as `AppContext` (`cursor_captured` uses
accessor methods to prevent direct mutation) — each new subsystem adds one
field to both structs and one line to `parts_mut()`. No trait
magic, no unsafe, no macros.

For the common case where only one subsystem is needed, the
individual accessors (`ctx.gpu()`, `ctx.input()`, etc.) are
more ergonomic. `parts_mut()` is the escape hatch for
simultaneous access.

### `AppDesc`

```rust
struct AppDesc {
    pub title: Cow<'static, str>,
    pub width: u32,
    pub height: u32,
    pub gpu: gpu::GpuConfig,
    pub target_fps: Option<f32>,
    pub max_dt: Option<f32>,
    #[cfg(feature = "audio")]
    pub audio: AudioConfig,
    // Future subsystems follow the same pattern:
    // #[cfg(feature = "physics")]
    // pub physics: PhysicsConfig,
}
```

`AppDesc` derives `Default`:
- `title`: `"Monarch".into()`
- `width`: `1280`
- `height`: `720`
- `gpu`: `GpuConfig::default()` (see `crates/gpu/DESIGN.md`
  for defaults: `B8G8R8A8SRGB`, `Fifo`, 2 images,
  `ColorAttachment`, validation on in debug builds)
- `target_fps`: `None` (no frame rate cap; vsync provides
  pacing when using `Fifo` present mode)
- `max_dt`: `Some(0.1)` (clamp dt to 100ms; `None` disables
  clamping)
- `audio` (when feature enabled): `AudioConfig::default()`

Each subsystem provides its own config type with sensible
defaults. Subsystem config fields on `AppDesc` are
feature-gated to match their `AppContext` counterparts — if
the feature is off, the config field doesn't exist.

The `gpu` field carries swapchain settings, device extensions,
and validation preferences. Dispatcher topology is declared
separately on the user's `GpuState` struct via derive macro
attributes. During initialization, the framework copies
`desc.title` into `gpu.application_name` automatically.
Applications needing custom device selection should use
`monarch-gpu` directly.

### Init sequence

The framework initializes all enabled subsystems before calling
`App::init()`. Each subsystem's init is driven by its config
from `AppDesc` and the sub-crate's own initialization API.

```
1. Copy desc.title into gpu_config.application_name
2. gpu::initialize::<G>(&gpu_config, extent, &window)
   → GpuContext<G>  (see crates/gpu/DESIGN.md for details)
3. Initialize other enabled subsystems:
   - [audio] AudioEngine::new(&desc.audio)
   - [physics] PhysicsEngine::new(&desc.physics)
   - etc.
4. Build AppContext from initialized subsystems
5. App::init(&mut ctx)
```

`FrameDriver::init()` validates the `AppDesc` before proceeding:
- `width` and `height` must be non-zero (a zero-extent window
  at startup is a configuration bug, not a minimize event).
- `target_fps`, if `Some`, must be positive and finite.
- `target_fps` must not be set when the present mode is `Fifo`
  (see Frame lifecycle for rationale).

Each subsystem owns its initialization — monarch-app calls
into the sub-crate's constructor, not the other way around.
The `GpuContext` is stored directly inside `AppContext` (not
destructured), preserving the state needed for swapchain
recreation on resize.

### Entry point

```rust
monarch_app::run::<MyApp>(AppDesc {
    title: "Sponza".into(),
    gpu: GpuConfig {
        swapchain: SwapchainConfig {
            present_mode: PresentMode::Mailbox,
            ..Default::default()
        },
        ..Default::default()
    },
    ..Default::default()
})?;
```

`run()` is backend-specific — each backend provides its own
implementation. The function signature is generic over the
app type:

```rust
pub fn run<T: App>(desc: AppDesc) -> anyhow::Result<()>
```

The user specifies their `App` type; the API is derived from
`<T::Gpu as GpuState>::Api`. The `AppDesc` type is shared
across backends.

`App::shutdown()` is the only reliable cleanup path. Code after
`run()` is not guaranteed to execute — winit's event loop takes
ownership of the thread on most platforms and may not return.
Poll-based backends like SDL3 return normally, but applications
should not depend on this for correctness.

## Example usage

Shows what a typical application looks like using the monarch-app
interface. Application-specific logic (shaders, scenes, cameras) is
replaced with `...` to focus on the framework API.

```rust
use monarch_app::{App, AppContext, AppDesc};
use monarch_gpu::{self as gpu, GpuState, GpuConfig};
use monarch_gpu::traits::*;
use monarch_gpu::types::*;

#[derive(GpuState)]
struct SimpleGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Transfer | Present)]
    pub main: A::Dispatcher,
}

struct MyApp {
    // Application-specific state (camera, scene, materials, etc.)
    // ...
}

impl App for MyApp {
    type Gpu = SimpleGpu<gpu::VulkanApi>;

    fn init(ctx: &mut AppContext<Self::Gpu>) -> anyhow::Result<Self> {
        // GPU is fully initialized. Access via ctx.gpu().
        let gpu = ctx.gpu();
        let shader = gpu.resource_manager.create_shader(/* ... */)?;

        // Create depth buffer, framebuffer resources, etc.
        // These are application-owned, not framework-managed.
        let depth = gpu.resource_manager.create_texture(&TextureDesc {
            format: ImageFormat::D32Float,
            usage: ImageUsage::DepthStencilAttachment,
            // ...
        })?;

        Ok(Self { /* ... */ })
    }

    fn update(&mut self, ctx: &mut AppContext<Self::Gpu>, dt: f32) -> anyhow::Result<()> {
        // Exit on Escape — request_exit() is on AppContext directly
        if ctx.input().is_key_pressed(KeyCode::Escape) {
            ctx.request_exit();
            return Ok(());
        }

        // Use parts_mut() when you need multiple subsystems
        // in the same scope.
        let p = ctx.parts_mut();

        // Application logic: camera, assets, game state, etc.
        // ...

        // Acquire swapchain image, record, submit, present.
        // All GPU interaction is user-driven. Errors propagate
        // via ?, triggering shutdown() automatically.
        let swapchain_image = p.gpu.swapchain.acquire_next_image()?;

        let mut cmd = p.gpu.state.main.begin_command_buffer()?;
        // ...record render passes, draw calls, etc...
        p.gpu.state.main.submit_command_buffer(cmd)?;

        p.gpu.swapchain.present()?;
        Ok(())
    }

    fn resize(
        &mut self,
        ctx: &mut AppContext<Self::Gpu>,
        width: u32,
        height: u32,
    ) -> anyhow::Result<()> {
        // Swapchain is already recreated by the framework
        // (via GpuContext::recreate_swapchain).
        // Recreate application-owned resources (depth buffer, etc.)
        // ...
        Ok(())
    }

    fn shutdown(&mut self, _ctx: &mut AppContext<Self::Gpu>) -> anyhow::Result<()> {
        // Clean up application resources.
        Ok(())
    }
}

fn main() -> anyhow::Result<()> {
    monarch_app::run::<MyApp>(AppDesc {
        title: "My App".into(),
        ..Default::default()
    })
}
```

### Multi-dispatcher example

An application using separate dispatchers for graphics and async
transfer:

```rust
use monarch_gpu::{self as gpu, GpuState, GpuConfig, SwapchainConfig};
use monarch_gpu::types::*;

// The derive macro handles dispatcher topology only.
// Swapchain and extension config live in GpuConfig on AppDesc.
#[derive(GpuState)]
struct MultiGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Present, priority = High)]
    pub graphics: A::Dispatcher,

    #[dispatcher(Transfer, priority = Low)]
    pub transfer: A::Dispatcher,
}

struct MyApp { /* ... */ }

impl App for MyApp {
    type Gpu = MultiGpu<gpu::VulkanApi>;

    fn init(ctx: &mut AppContext<Self::Gpu>) -> anyhow::Result<Self> {
        let gpu = ctx.gpu_mut();

        // Named access — no index juggling
        let cmd = gpu.state.graphics.begin_command_buffer()?;
        // ...

        // Async uploads on the transfer queue
        let transfer_cmd = gpu.state.transfer.begin_command_buffer()?;
        // ...
    }
    // ...
}

fn main() -> anyhow::Result<()> {
    monarch_app::run::<MyApp>(AppDesc {
        title: "Multi-Queue App".into(),
        gpu: GpuConfig {
            swapchain: SwapchainConfig {
                present_mode: PresentMode::Mailbox,
                image_count: 3,
                ..Default::default()
            },
            extensions: DeviceExtensions {
                mesh_shaders: ExtensionPreference::Optional,
            },
            ..Default::default()
        },
        ..Default::default()
    })
}
```

### Deferred-present pattern (CPU/GPU pipelining)

With `Fifo`, `present()` blocks on vsync inside `update()`,
preventing CPU work for the next frame from starting. To overlap
CPU and GPU work, defer presentation: present frame N-1 at the
start of frame N's `update()` call. This is not required but
significantly improves throughput under vsync.

```rust
struct MyApp {
    pending_present: Option<SwapchainImage>,
    // ...
}

impl App for MyApp {
    // ...
    fn update(&mut self, ctx: &mut AppContext<Self::Gpu>, dt: f32) -> anyhow::Result<()> {
        let p = ctx.parts_mut();

        // Present the previous frame (blocks on vsync, but
        // this frame's CPU work is already done).
        if let Some(image) = self.pending_present.take() {
            p.gpu.swapchain.present(image)?;
        }

        // CPU work for this frame: input, game logic, etc.
        // ...

        // Acquire, record, submit — but don't present yet.
        let image = p.gpu.swapchain.acquire_next_image()?;
        let mut cmd = p.gpu.state.main.begin_command_buffer()?;
        // ...record render passes...
        p.gpu.state.main.submit_command_buffer(cmd)?;

        // Defer presentation to next frame.
        self.pending_present = Some(image);
        Ok(())
    }

    fn resize(
        &mut self,
        _ctx: &mut AppContext<Self::Gpu>,
        _width: u32,
        _height: u32,
    ) -> anyhow::Result<()> {
        // IMPORTANT: Drop the pending present before the framework
        // recreates the swapchain. The held SwapchainImage belongs
        // to the old swapchain — presenting it after recreation is
        // undefined behavior. resize() is called after swapchain
        // recreation, so dropping here is safe.
        self.pending_present = None;
        // Recreate application-owned size-dependent resources...
        Ok(())
    }

    fn shutdown(&mut self, ctx: &mut AppContext<Self::Gpu>) -> anyhow::Result<()> {
        // Present any remaining frame before exit.
        if let Some(image) = self.pending_present.take() {
            ctx.gpu_mut().swapchain.present(image)?;
        }
        Ok(())
    }
}
```

## Frame lifecycle

Each frame, the backend feeds platform events to `InputState`
(translating to monarch-input types), then calls
`FrameDriver::tick()`. Inside `tick()`:

```
0. If pending_swapchain_config is Some: drain it, update
   swapchain_config, wait for GPU idle, recreate swapchain.
   Re-validate Fifo+target_fps after resolution (warn and
   suppress target_fps sleep if resolved mode is Fifo).
0b. If pending_extent is Some and differs from current extent:
   handle_resize (wait for GPU idle if not already idle from
   step 0, recreate swapchain, call App::resize()). If extent
   is zero, skip swapchain recreation, set minimized = true,
   and continue with the remaining tick steps — update() still
   runs. If extent is non-zero, set minimized = false.
1. Calculate dt (seconds, f32, clamped to max_dt if set)
2. App::update(&mut AppContext, dt) -> Result<()>
3. InputState::end_frame()
4. If target_fps is set (and not suppressed by Fifo fallback),
   sleep for remaining frame budget (hybrid: sleep bulk, then
   spin-wait remainder). If minimized and no target_fps, sleep
   16ms to prevent CPU spin.
5. Return:
   - Err from update → propagate via ?
   - exit_requested → return Ok(FrameAction::Exit)
   - otherwise → return Ok(FrameAction::Continue)
```

`tick()` does **not** call `App::shutdown()` — it only returns
a status. The backend is responsible for calling
`driver.shutdown()` when it receives `Exit` or `Error`, then
breaking the event loop. This keeps shutdown ownership in one
place (the backend) and avoids double-shutdown bugs.

`dt` is in **seconds** as `f32`. When `AppDesc::max_dt` is
`Some(cap)` (default `Some(0.1)`), the framework clamps dt to
`cap` seconds. This prevents large spikes from debugger pauses,
OS sleep, or window drag stalls from causing simulation
explosions. Set `max_dt` to `None` to disable clamping. `f32` provides sufficient precision for clamped
per-frame deltas; users implementing fixed-timestep accumulators
should use `f64` for their internal accumulator variable.

**Frame pacing**: When `AppDesc::target_fps` is set (e.g.,
`Some(60.0)`), `FrameDriver` sleeps after each frame to hit the
target rate. The value must be positive and finite —
`FrameDriver::init()` returns an error otherwise. When `None`,
no throttling is applied — pacing comes entirely from the present
mode (e.g., `Fifo` blocks on vsync). With uncapped present modes
like `Mailbox` or `Immediate` and no `target_fps`, the loop runs
as fast as possible.

**Fifo + target_fps is rejected**: The framework rejects the
combination of `target_fps: Some(...)` with `Fifo` present mode,
because `Fifo` blocks in `present()` until the next vsync and
`target_fps` sleeps after `update()` — together they double-wait,
producing half the expected frame rate. Use `target_fps` with
`Mailbox` or `Immediate`, or use `Fifo` alone for vsync pacing.

This validation runs **after swapchain config resolution**, not
against the requested present mode. If a user requests `Mailbox`
but the surface only supports `Fifo`, `resolve_swapchain_config`
falls back to `Fifo` — the validation catches this resolved
result. `FrameDriver::init()` returns an error in this case.

The same check is applied at runtime: when `FrameDriver` drains
`pending_swapchain_config` in step 0 of `tick()`, it re-validates
the resolved present mode against the active `target_fps`. If the
resolved mode is `Fifo` and `target_fps` is set, the framework
emits a `tracing::warn!` and skips the `target_fps` sleep for
subsequent frames (rather than silently double-waiting). This
prevents the double-wait from reappearing when a user switches
present mode at runtime via `set_swapchain_config()`.

**Precision**: The frame pacer uses a hybrid sleep+spin
approach. It sleeps for the bulk of the remaining budget minus
a safety margin (~2ms), then spin-waits for the final portion.
This avoids the platform-dependent granularity of
`std::thread::sleep` alone (1-15ms on most OSes — on Windows,
the default timer resolution is ~15.6ms, which would make
`sleep`-only pacing unusable for 60fps targets). The spin-wait
tail keeps CPU usage slightly higher than a pure sleep but
ensures frame times land within ~100μs of the target.

**Panic handling**: If `update()` panics, the panic unwinds
normally through `FrameDriver`. GPU resources are cleaned up by
their `Drop` impls (RAII), which run during unwinding.
`App::shutdown()` is **not** called on panic — it only runs on
graceful exit (via `request_exit()` or `Err` return).

Key implications:
- Event ingestion happens in the backend before `tick()`, not
  inside it. The backend translates and feeds events to
  `InputState` as they arrive.
- Input deltas (mouse movement, press/release edges) are valid
  during `update()` and `resize()`, and reset after `update()`
  returns. Other lifecycle callbacks (`focused`, `suspended`,
  `resumed`) should not rely on input edge state.
- The user is responsible for all GPU work in `update()` —
  swapchain acquisition, resource creation, command buffer
  recording, submission, and presentation. The framework is not
  in the rendering path.

## Resize handling

The framework automatically recreates the swapchain when the window
is resized. Backends **coalesce** resize events by storing the
latest pending extent as it arrives during event processing. The
pending extent is not acted on immediately — instead, `tick()`
handles it at the start of each frame (see Frame lifecycle, step 0b).
This avoids calling `device_wait_idle()` dozens of times during a
drag-resize sequence.

Inside `tick()`, the pending resize is processed after any pending
swapchain config change (step 0). `handle_resize` first checks
whether the new extent matches the current swapchain extent — if
so, it returns early (no-op). This avoids unnecessary GPU idle
waits on duplicate resize events. Otherwise, it waits for the GPU
to be idle (via `device_wait_idle()`), then calls
`GpuContext::recreate_swapchain()` with the current
`SwapchainConfig` (which may have just been updated from a pending
config change) and the new window extent.

`recreate_swapchain` re-queries surface capabilities, resolves the
config (falling back present mode to `Fifo` if unsupported,
clamping image count and extent to surface limits), and creates
the new swapchain. If the extent is zero (window minimized), the
framework skips swapchain recreation, sets
`AppContext::minimized` to `true`, and continues calling
`tick()`. The swapchain is not available during this time —
`acquire_next_image` will return an error. Applications should
check `ctx.is_minimized()` and skip rendering when minimized.
`update()` continues to run so that CPU-side work (audio,
networking, game logic) is not interrupted.

`AppContext` exposes:

```rust
impl<G: gpu::GpuState> AppContext<G> {
    pub fn is_minimized(&self) -> bool;
}
```

`FrameDriver` manages this flag: it is set to `true` when a
resize to zero extent is processed and cleared to `false` when
a non-zero resize restores the window. When `is_minimized()`
is `true` and no `target_fps` is set, `tick()` inserts a 16ms
sleep after `update()` to prevent the loop from spinning at
100% CPU usage.

When the
window is un-minimized, the backend receives another resize event
with a non-zero extent, which triggers `handle_resize` normally
and recreates the swapchain. After successful recreation,
`App::resize()` is called exactly once with the new dimensions.
If swapchain recreation or `App::resize()` returns `Err`, the
error propagates through `tick()` as `Err`, triggering the
same shutdown path as an `update()` error.

**Note on `device_wait_idle()`**: v1 uses a full GPU idle wait
before swapchain recreation, which stalls the entire pipeline
(~33ms with a 2-frame ring buffer at 60fps). This is acceptable
for v1 given resize coalescing limits the frequency, but a future
optimization should use per-swapchain timeline semaphore waits to
drain only swapchain-related work rather than all in-flight GPU
commands.

Application-owned resources that depend on window dimensions (depth
buffers, render targets, projection matrices) must be recreated by
the user in `resize()`.

`width` and `height` are in **physical pixels**, matching the
Vulkan swapchain extent. `InputState` also reports cursor
positions in **physical pixels** — backends translate from
logical coordinates (e.g., winit's default) during event
ingestion. This ensures a consistent coordinate space between
input and rendering. On HiDPI displays, physical pixels differ
from logical (screen-coordinate) pixels. The DPI scale factor
is available via `InputState::scale_factor()` for applications
that need it (e.g., UI scaling). Higher-level DPI-aware
coordinate translation is the user's responsibility for v1.

## Scope summary

### What the framework handles

- **Window creation** via the active backend
- **GPU bootstrap**: via `gpu::initialize()` — Vulkan instance,
  device selection (ranked by device type), surface, capability
  prediction, variant selection, dispatchers, swapchain — driven
  by the user's `GpuState` type and `GpuConfig`
- **Swapchain recreation**: automatic on window resize via
  `GpuContext::recreate_swapchain()`
- **Event loop**: backend-specific driver, internalizing the
  `Option<AppState>` dance (winit) or poll loop (SDL3) so
  `App::init()` feels like it runs first
- **Input state**: keyboard/mouse tracking via `monarch-input`
- **Cursor capture**: enforced by the backend via
  `AppContext::set_cursor_captured()`
- **Delta time**: calculated per frame (seconds, clamped by default
  to 0.1s via `max_dt`, configurable or disableable),
  passed to `update()`
- **Lifecycle hooks**: focus, suspend/resume notifications

### What the framework does NOT handle

- Depth buffers, render targets — user-owned, created in `init()`
  and recreated in `resize()`
- Swapchain acquisition and presentation — user-driven in
  `update()`
- Cameras, scenes, materials, asset loading — user-owned
- Command buffer lifecycle — user creates, records, and submits
  via dispatchers in `update()`
- Render pass structure — user calls `begin_rendering()` /
  `end_rendering()` in `update()`
- Fixed-timestep scheduling — users who need this can implement
  an accumulator in `update()`
- CPU/GPU pipelining — see the deferred-present pattern example
  for how to overlap CPU and GPU work under `Fifo`
- Window operations beyond cursor capture (title changes, etc.) —
  use the windowing library directly in v1
- Custom event loop structures — use `monarch-gpu` directly

## Backend architecture

### Backend decoupling

Windowing libraries differ fundamentally in their event loop
models — winit uses callback-driven ownership (`ApplicationHandler`),
SDL3 uses traditional polling (`SDL_PollEvent`). Trying to abstract
over this with a trait leads to awkward adapters that fight one
model or the other.

Instead, the abstraction boundary is `FrameDriver` — shared frame
logic that any backend calls into:

```rust
enum FrameAction {
    Continue,
    Exit,
}

struct FrameDriver<T: App, C: Clock = DefaultClock> {
    app: T,
    ctx: AppContext<T::Gpu>,
    swapchain_config: gpu::SwapchainConfig,
    pending_extent: Option<(u32, u32)>,
    shutdown_called: bool,
    clock: C,
    last_frame: Instant,
}

/// Injectable time source for dt calculation and frame pacing.
/// `DefaultClock` uses `Instant::now()` and `thread::sleep`.
/// Tests can supply a synthetic clock to drive the frame loop
/// deterministically.
trait Clock {
    fn now(&self) -> Instant;
    fn sleep(&self, duration: Duration);
}

impl<T: App> FrameDriver<T> {
    /// Initialize all subsystems (gpu::initialize(), etc.),
    /// build AppContext, call App::init().
    fn init(
        window: &(impl HasWindowHandle + HasDisplayHandle),
        width: u32,
        height: u32,
        desc: &AppDesc,
    ) -> Result<Self>;

    // --- Backend-facing methods ---
    // These are the only methods backends should use to feed
    // events into the framework. Internal state (AppContext
    // fields, input_state, etc.) is not accessed directly.
    // This keeps the backend interface stable if backends are
    // ever extracted to separate crates.

    /// Store a pending resize extent. Coalesced and processed
    /// inside tick() (step 0b), not immediately.
    fn set_pending_extent(&mut self, width: u32, height: u32);

    /// Feed a translated key event into InputState.
    fn feed_key_event(&mut self, event: input::KeyEvent);

    /// Feed a translated mouse button event into InputState.
    fn feed_mouse_button(&mut self, event: input::MouseButtonEvent);

    /// Feed a cursor movement into InputState.
    fn feed_cursor_moved(&mut self, x: f32, y: f32);

    /// Feed a scroll event into InputState.
    fn feed_scroll(&mut self, delta: input::ScrollDelta);

    /// Notify that the window's focus state changed.
    /// Calls App::focused().
    fn handle_focused(&mut self, focused: bool) -> Result<()>;

    /// Request application exit (e.g., from a CloseRequested
    /// event). Equivalent to ctx.request_exit().
    fn request_close(&mut self);

    // --- Frame lifecycle methods ---

    /// Run one frame: calculate dt, call App::update(),
    /// end_frame input. Returns the frame outcome for the
    /// backend to act on. Errors propagate via `?`.
    fn tick(&mut self) -> Result<FrameAction>;

    /// Wait for GPU idle (device_wait_idle), call
    /// App::shutdown(), then tear down subsystems in reverse
    /// initialization order. If App::shutdown() returns Err,
    /// the error is logged (e.g., via tracing::error!) but
    /// not propagated — the process is exiting regardless.
    /// Idempotent: checks `shutdown_called` and no-ops on
    /// subsequent calls (winit can deliver events after
    /// `exit()` is requested).
    fn shutdown(&mut self);
}
```

If `App::init()` returns `Err`, the `App` value was never
constructed, so `App::shutdown()` is not called. Already-
initialized subsystems (GPU context, audio, etc.) are cleaned
up via their `Drop` impls when `FrameDriver::init()` unwinds
— consistent with the project's RAII principle.

`FrameDriver` accesses `AppContext`'s private fields internally
(same crate). Backends interact with `FrameDriver` exclusively
through its public methods (`feed_key_event()`,
`set_pending_extent()`, `request_close()`, `tick()`, etc.) —
they never touch `AppContext` or `InputState` directly. This
ensures backends can be extracted to separate crates in the
future without changing `FrameDriver`'s internal implementation.

Each backend is a thin wrapper that owns the event loop and
delegates to `FrameDriver`:

```rust
// winit backend (callback-driven)
// driver and init_error are stored in the ApplicationHandler impl.
// On init failure or update error, the error is stashed and the
// event loop is exited. run() returns the stashed error.
pub fn run<T: App>(desc: AppDesc) -> anyhow::Result<()> {
    let event_loop = EventLoop::new()?;
    let mut driver: Option<FrameDriver<T>> = None;
    let mut stashed_error: Option<anyhow::Error> = None;

    event_loop.run_app(|event, elwt| {
        match event {
            Resumed => {
                if driver.is_none() {
                    // First Resumed: create window, init framework
                    match FrameDriver::init(&window, ...) {
                        Ok(d) => {
                            driver = Some(d);
                            window.request_redraw();
                        }
                    Err(e) => {
                        stashed_error = Some(e);
                        elwt.exit();
                    }
                    }
                } else {
                    // Subsequent Resumed (e.g., mobile un-suspend):
                    // future suspended/resumed callbacks would go here.
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(s) => {
                // Store pending extent — coalesced and handled
                // inside tick() (step 0b), not here.
                driver.set_pending_extent(s.width, s.height);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                driver.feed_key_event(translate_winit_key(&event));
            }
            WindowEvent::CloseRequested => {
                driver.request_close();
            }
            // Also handle: MouseInput, CursorMoved, MouseWheel,
            // Focused (→ App::focused()), and other input events
            // — omitted for brevity.
            WindowEvent::RedrawRequested => {
                match driver.tick() {
                    Ok(FrameAction::Continue) => {
                        window.request_redraw();
                    }
                    Ok(FrameAction::Exit) => {
                        driver.shutdown();
                        elwt.exit();
                    }
                    Err(e) => {
                        driver.shutdown();
                        stashed_error = Some(e);
                        elwt.exit();
                    }
                }
            }
            // ...
        }
    });

    if let Some(e) = stashed_error { return Err(e); }
    Ok(())
}
```

```rust
// SDL3 backend (poll-driven)
pub fn run<T: App>(desc: AppDesc) -> anyhow::Result<()> {
    let sdl = sdl3::init()?;
    // create window
    let mut driver = FrameDriver::init(&window, ...)?;

    loop {
        while let Some(event) = sdl.poll_event() {
            match event {
                Event::Window { win_event: Resized(w, h), .. } => {
                    // Store pending extent — coalesced and handled
                    // inside tick() (step 0b), not here.
                    driver.set_pending_extent(w, h);
                }
                Event::KeyDown { keycode, .. } => {
                    driver.feed_key_event(translate_sdl_key(keycode));
                }
                // Also handle: MouseMotion, MouseButton, focus/suspend
                // events, etc. — omitted for brevity.
                Event::Quit { .. } => { driver.shutdown(); return Ok(()); }
                _ => {}
            }
        }
        match driver.tick() {
            Ok(FrameAction::Continue) => {}
            Ok(FrameAction::Exit) => { driver.shutdown(); return Ok(()); }
            Err(e) => { driver.shutdown(); return Err(e); }
        }
    }
}
```

GPU bootstrap only needs `HasWindowHandle + HasDisplayHandle`
(from the `raw-window-handle` crate), which both winit and SDL3
window types implement. No windowing-library types leak into the
shared core.

### Backend selection

Backends are feature-gated within the single `monarch-app` crate:

```toml
[features]
default = ["winit"]
winit = ["dep:winit"]
sdl3 = ["dep:sdl3"]
```

Exactly one backend must be active. Enabling both `winit` and
`sdl3` simultaneously, or enabling neither (e.g.,
`default-features = false` without a backend), are both compile
errors enforced via `compile_error!` with a diagnostic message.

winit is the default and only implemented backend. The architecture
supports future alternatives without breaking the `App` trait or
any user-facing types. If a third backend ever materializes, the
backends can be extracted into separate crates
(`monarch-app-winit`, `monarch-app-sdl3`) without changing user
code — only the dependency line in `Cargo.toml`.

### Impact on monarch-input

**Prerequisite**: `monarch-input` requires its own design spec
(`crates/input/DESIGN.md`) before monarch-app implementation can
begin. The following decisions must be resolved there, as they
directly constrain monarch-app's backend translation layer and
`AppContext` ergonomics.

**All monarch-input API references in this document are
provisional.** Method names (`end_frame()`, `handle_key_event()`,
`is_key_pressed()`), type names (`InputState`, `KeyCode`,
`MouseButton`), coordinate-space assumptions (physical pixels),
and the `scale_factor()` accessor are working assumptions that
will be confirmed or revised once the input crate's design is
finalized. Implementation should not hard-code these until the
input spec exists.

Decisions to resolve in the input spec:

- **State model**: polled state (`is_key_pressed`) vs event queue
  vs both
- **Edge detection**: `just_pressed` / `just_released` semantics
  and the `end_frame()` reset contract
- **Mouse state**: cursor position coordinate space (physical
  pixels), delta accumulation strategy, scroll events
- **Key types**: `KeyCode` and `MouseButton` enum design, mapping
  of platform-specific keys to `KeyCode::Unknown`
- **Mutation surface**: which `handle_*` methods `InputState`
  exposes for backends to feed events into

`monarch-input` uses its own `KeyCode` and `MouseButton` enums,
not re-exports from any windowing library. This keeps the core
input API stable across backend changes and winit version bumps.

Each backend translates platform events into monarch-input types
before feeding them to `InputState`. Translation must be an
exhaustive match over every platform key variant, mapping unknown
or unmappable keys to `KeyCode::Unknown`. Convenience methods like
`handle_winit_key_event()` are not part of monarch-input's public
API; they live in the backend.

## Dependencies

- `anyhow` (required) — error type for `App` trait methods
- `monarch-gpu` (required) — GPU abstraction (includes `GpuState`
  trait, `GpuState` derive macro via `monarch-gpu-macros`,
  `GpuConfig`, `GpuContext`, and `gpu::initialize()`)
- `monarch-input` (required) — input state and query API
- `raw-window-handle` (required) — backend-agnostic window handles
- `winit` (optional, default) — windowing and event loop
- `sdl3` (optional) — alternative windowing backend

Does NOT depend on `monarch-assets`, `monarch-rendering`, or
`monarch-tasks`. Those remain opt-in by the application.

## Subsystem integration pattern

Every subsystem integrated into monarch-app follows the same
checklist. GPU and input are the initial subsystems; audio,
physics, and scheduling will follow as they are built.

### Checklist for adding a subsystem

1. **Feature-gated dependency** in `Cargo.toml`:
   `audio = ["dep:monarch-audio"]`
2. **Config type on `AppDesc`** (feature-gated field):
   `#[cfg(feature = "audio")] pub audio: AudioConfig`
3. **Concrete field on `AppContext`** (feature-gated, not
   `Option<T>`):
   `#[cfg(feature = "audio")] audio_engine: AudioEngine`
4. **Accessor methods on `AppContext`** (feature-gated impl
   block):
   `audio(&self) -> &AudioEngine`,
   `audio_mut(&mut self) -> &mut AudioEngine`
5. **Field on `AppContextParts`** (feature-gated):
   `#[cfg(feature = "audio")] pub audio: &'a mut AudioEngine`
6. **Line in `parts_mut()`**: wire the new field
7. **Init in `FrameDriver::init()`**: call the sub-crate's
   initialization (e.g., `AudioEngine::new(&desc.audio)`)
8. **Shutdown in `FrameDriver::shutdown()`**: call any cleanup
   the subsystem requires

The subsystem owns its own initialization and shutdown logic.
monarch-app calls into the sub-crate's API, keeping framework
code thin. Users access all subsystems through the same uniform
pattern: `ctx.subsystem()` / `ctx.subsystem_mut()`, or via
`ctx.parts_mut().subsystem` for split borrows.

## Testing

`monarch-app` requires a window and GPU, so `App` implementations
cannot be tested end-to-end in headless CI. The recommended
testing pattern is to extract application logic into standalone
functions that accept individual subsystem references:

```rust
fn handle_movement(input: &InputState, camera: &mut Camera, dt: f32) {
    if input.is_key_pressed(KeyCode::W) {
        camera.move_forward(dt);
    }
    // ...
}

// In App::update():
let p = ctx.parts_mut();
handle_movement(p.input, &mut self.camera, dt);
```

These functions are testable without any framework dependency —
construct an `InputState`, inject synthetic events, and assert
on the output. The same applies to any logic that operates on
`&GpuContext` or other subsystem references.

`FrameDriver` is the natural seam for a future headless/test
backend. If headless testing becomes necessary, a `test` feature
could provide a backend that stubs the window and allows
programmatic frame driving.

### FrameDriver unit tests

`FrameDriver` contains most of the crate's non-trivial logic and
is testable without a window or GPU by using a mock `App` and the
injectable `Clock` trait. The following tests should be
implemented:

1. **dt clamping**: Synthetic `Clock` returns a large time gap
   (e.g., 2s). Verify the dt passed to `update()` is clamped to
   `max_dt`. Verify `max_dt: None` passes the raw value through.
2. **Frame pacing**: Synthetic `Clock` with controllable `sleep`.
   Verify that with `target_fps: Some(60.0)`, the pacer sleeps
   for approximately the remaining frame budget after `update()`.
3. **Resize coalescing**: Call `set_pending_extent()` multiple
   times before `tick()`. Verify `handle_resize` executes once
   with the final extent value.
4. **Resize deduplication**: Call `set_pending_extent()` with the
   current extent. Verify `handle_resize` is a no-op (no GPU
   idle wait, no `App::resize()` call).
5. **Config change + resize ordering**: Set both
   `pending_swapchain_config` and `pending_extent` before
   `tick()`. Verify config is applied first, then resize uses
   the updated config. Only one swapchain recreation occurs.
6. **Minimized window (zero extent)**: Call
   `set_pending_extent(0, 0)` then `tick()`. Verify swapchain
   recreation is skipped and `update()` is still called. Then
   set a non-zero extent and verify recreation occurs and
   `App::resize()` is called.
7. **Shutdown idempotency**: Call `shutdown()` twice. Verify
   `App::shutdown()` runs exactly once (second call is a no-op
   via `shutdown_called` flag).
8. **exit_requested → FrameAction::Exit**: Call
   `ctx.request_exit()` inside `update()`. Verify `tick()`
   returns `Ok(FrameAction::Exit)`.
9. **Err from update propagates**: `update()` returns `Err`.
   Verify `tick()` returns the error via `?`.
10. **Init validation**: Verify `FrameDriver::init()` rejects
    zero width/height, negative/infinite `target_fps`, and
    `Fifo` + `target_fps` combination with descriptive errors.
    These fail before `gpu::initialize()` is called.
11. **Shutdown on error path**: After `tick()` returns `Err`,
    verify the backend calls `shutdown()` and
    `App::shutdown()` runs exactly once with GPU idle.

These tests require no GPU — `FrameDriver` operates on the mock
`App`'s return values and the synthetic `Clock`'s time. The mock
`App` records which callbacks were invoked and with what arguments
for assertion.

## Threading

v1 is single-threaded — the event loop and `App` callbacks run
on one thread. The exact sharing mechanism for `monarch-tasks`
integration (e.g., `Arc`-wrapped subsystems, scoped thread
access to `AppContext` fields) is deferred until that design is
finalized.

To prevent accidental introduction of `!Send` types that would
block future multi-threaded use, `GpuState` requires
`Send + Sync`:

```rust
pub trait GpuState: Sized + Send + Sync {
    type Api: Api;
    // ...
}
```

Add a compile-time assertion in the crate:

```rust
fn _assert_send_sync<G: GpuState>() {
    fn check<T: Send + Sync>() {}
    check::<AppContext<G>>();
}
```

This ensures violations are caught during development rather
than discovered during the threading integration.
