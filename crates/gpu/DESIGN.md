# GPU Initialization Design

## Purpose

Provide a simple interface for initializing monarch-gpu. The
current init sequence requires ~5 ordered API calls with manual
index bookkeeping for dispatchers. This design replaces that with
two things:

1. A `GpuState` derive macro for declaring dispatcher topology
   (the part that benefits from named fields and fallback
   variants).
2. A `GpuConfig` struct for everything else (swapchain,
   extensions, validation — plain data that doesn't need macro
   magic).

Together with an `initialize` function, these reduce GPU setup
to: declare your dispatchers, fill in a config, call one
function.

## Scope

This design covers single-GPU, windowed initialization — the
common case for game applications. The following are explicitly
**out of scope**:

- **Multi-GPU**: selecting or using multiple physical devices
- **Headless / compute-only**: initialization without a window
  or surface
- **Multi-window**: creating multiple swapchains or surfaces

These use cases can continue to use the existing step-by-step
API directly. The `A: Api` type parameter is generic to support
future rendering backends beyond Vulkan.

## Problem

Initializing monarch-gpu today looks like this (from sponza):

```rust
// 1. Create instance
let instance = A::initialize(gpu::InstanceCreateDesc {
    application_name: title,
    application_version: 1,
    raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
    ..Default::default()
})?;

// 2. Create surface
let surface = instance.create_surface(&window)?;

// 3. Enumerate devices
let device_details = instance.enumerate_devices(Some(&surface))?;
let device_id = device_details.iter().next().map(|d| d.device_id);

// 4. Create device — dispatchers come back as a Vec
let gpu::DeviceResources {
    mut resource_manager,
    dispatchers,
} = instance.create_device(gpu::DeviceCreateDesc {
    device_id: device_id.unwrap(),
    dispatcher_descs: &[gpu::DispatcherDesc {
        capabilities: gpu::DispatchCapabilities::Graphics
            | gpu::DispatchCapabilities::Present
            | gpu::DispatchCapabilities::Transfer,
        priority: gpu::Priority::Medium,
    }],
    extensions: gpu::DeviceExtensions::default(),
    ..Default::default()
})?;
let dispatcher = dispatchers.into_iter().next().unwrap();

// 5. Create swapchain
let swapchain = instance.create_swapchain(gpu::SwapchainCreateDesc {
    resource_manager: resource_manager.clone(),
    surface: surface.clone(),
    image_count: 2,
    extent: gpu::Extent2D { width, height },
    format: gpu::ImageFormat::B8G8R8A8SRGB,
    present_mode: gpu::PresentMode::Fifo,
    usage: gpu::ImageUsage::ColorAttachment,
    old_swapchain: None,
})?;
```

The problems:

- **Index bookkeeping**: dispatchers come back as `Vec<A::Dispatcher>`,
  so the user maps by position: "I asked for two dispatchers in
  this order, so `dispatchers[0]` is graphics and `dispatchers[1]`
  is transfer." This is fragile.
- **Boilerplate**: five calls with overlapping configuration that
  every application must repeat.
- **No fallback story**: different GPUs expose different queue
  families. There's no structured way to declare "try dedicated
  transfer, fall back to shared."

## Solution overview

### Dispatcher topology: `GpuState` derive macro

The macro handles the part that actually benefits from
code generation — mapping dispatcher declarations to named struct
fields, with optional enum-based fallbacks for hardware variance.

For the simple case (no fallbacks), use a struct:

```rust
#[derive(GpuState)]
struct MyGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Transfer | Present)]
    pub main: A::Dispatcher,
}
```

For hardware-dependent configurations, use an enum where each
variant is a complete dispatcher topology ranked by preference.
The primary purpose of enum variants is to adapt to different
queue family availability across GPUs — for example, falling
back from a dedicated transfer queue to a single shared queue
when the hardware doesn't expose separate queue families.

Variants can optionally declare required device extensions via
`requires(...)`, which is useful when a different queue topology
pairs naturally with a specific feature (e.g., a mesh shading
variant that also uses a dedicated transfer queue):

```rust
#[derive(GpuState)]
enum MyGpu<A: gpu::Api> {
    #[gpu(priority = 1, requires(mesh_shaders))]
    DedicatedTransfer {
        #[dispatcher(Graphics | Compute | Present, priority = High)]
        graphics: A::Dispatcher,

        #[dispatcher(Transfer, priority = Low)]
        transfer: A::Dispatcher,
    },

    #[gpu(priority = 2)]
    SingleQueue {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}
```

### Everything else: `GpuConfig`

Swapchain settings, extensions, validation — these are plain data.
A regular struct with `Default` is simpler and more flexible than
macro attributes:

```rust
pub struct GpuConfig {
    pub application_name: String,
    pub application_version: u32,
    pub swapchain: SwapchainConfig,
    pub extensions: DeviceExtensions,
    pub enable_validation: bool,
}

pub struct SwapchainConfig {
    /// Required — swapchain creation fails if the surface does
    /// not support this format. Color space mismatches (e.g.,
    /// SRGB vs UNORM) change rendering output, so silent
    /// fallback would be incorrect.
    pub format: ImageFormat,
    /// Preferred present mode. If the surface does not support
    /// this mode, `initialize` falls back to `Fifo` (the only
    /// mode guaranteed by the Vulkan spec).
    pub present_mode: PresentMode,
    /// Preferred minimum image count. Clamped to the surface's
    /// `[min_image_count, max_image_count]` range (where
    /// `max_image_count == 0` means no upper limit).
    pub image_count: u32,
    pub usage: ImageUsage,
}
```

`SwapchainConfig` is also used at runtime for swapchain
recreation (e.g., changing present mode from a settings menu).
See `GpuContext::recreate_swapchain`.

#### Defaults

`GpuConfig::default()`:
- `application_name`: `"Monarch Application"`
- `application_version`: `1`
- `swapchain`: `B8G8R8A8SRGB`, `Fifo`, 2 images,
  `ColorAttachment` usage
- `extensions`: `DeviceExtensions::default()`
  (`mesh_shaders: Optional`)
- `enable_validation`: `cfg!(debug_assertions)` — on in debug
  builds, off in release

Swapchain `extent` is not part of the config — it is a
physical property of the window that changes on resize. It is
passed as a separate parameter to `initialize` and
`recreate_swapchain`, keeping `SwapchainConfig` a pure
user-intent struct that could be serialized to a settings file.

### The `initialize` function

Ties everything together. Takes the config, the initial window
extent, a window handle (for surface creation), and the
`GpuState` type:

```rust
pub fn initialize<G: GpuState>(
    config: &GpuConfig,
    extent: Extent2D<u32>,
    window: &(impl HasWindowHandle + HasDisplayHandle),
) -> Result<GpuContext<G>, GpuInitError>
```

`GpuConfig.extensions` fields use `ExtensionPreference`
(`Required`, `Optional`, or `Disabled`) to control what gets
requested at the device level.

Returns a `GpuContext` containing the initialized state:

```rust
pub struct GpuContext<G: GpuState> {
    pub state: G,
    pub instance: <G::Api as Api>::Instance,
    pub surface: <G::Api as Api>::Surface,
    pub resource_manager: <G::Api as Api>::ResourceManager,
    pub swapchain: <G::Api as Api>::Swapchain,
    pub capabilities: DeviceCapabilities,
    device_id: DeviceId,
}

`GpuContext` is `Send + Sync` when `G::Api`'s associated types are
(which the Vulkan backend satisfies via internal `Arc`
reference counting). `recreate_swapchain` takes `&mut self`,
requiring exclusive access — callers must synchronize
externally (e.g., hold the context behind a `Mutex` or ensure
single-threaded access during resize).

impl<G: GpuState> GpuContext<G> {
    /// Recreate the swapchain with new settings and/or size.
    /// Typically called on window resize or when the user
    /// changes graphics settings (present mode, etc.).
    ///
    /// Internally re-queries `SurfaceDetails` for the current
    /// device (surface capabilities are per-device in Vulkan),
    /// then applies the same resolution rules as `initialize`:
    /// present mode falls back to Fifo if unsupported, image
    /// count is clamped to surface limits, extent is clamped
    /// to surface min/max, and format must be supported or an
    /// error is returned.
    ///
    /// Returns `GpuInitError::ZeroExtent` if `extent` is zero
    /// in either dimension — the caller should skip recreation
    /// and retry when the window becomes visible again.
    pub fn recreate_swapchain(
        &mut self,
        config: &SwapchainConfig,
        extent: Extent2D<u32>,
    ) -> Result<(), GpuInitError> { ... }
}
```

`recreate_swapchain` re-queries surface capabilities via a
new method on the `Instance` trait:

```rust
/// Query surface capabilities for a specific device.
/// Used by `recreate_swapchain` to get current surface
/// state without full device re-enumeration.
fn query_surface_details(
    &self,
    device_id: DeviceId,
    surface: &A::Surface,
) -> Result<SurfaceDetails, Box<dyn Error>>;
```

Internally, `initialize` does:

1. Call `A::initialize()` with the config's validation setting
   and the window's display handle.
2. Create a surface from the window handle.
3. Enumerate devices (passing the surface) and call
   `select_device` with `config.extensions` to pick the best
   candidate (see "Device selection" below). Devices that lack
   surface support or that cannot satisfy `Required` extensions
   are rejected here with clear diagnostics.
   `DeviceDetails` includes per-queue-family
   information (`Vec<QueueFamilyInfo>`), feature support flags,
   and `surface_details: Option<SurfaceDetails>` queried
   against the specific physical device. Surface capabilities
   (formats, present modes, extents) are per-device in Vulkan,
   so the `SurfaceDetails` on the selected device is the
   authoritative source for swapchain resolution in step 8.
4. Predict `DeviceCapabilities` from the device's reported
   feature support filtered by `GpuConfig.extensions`, using
   the shared `predict_capabilities` function (see "Capability
   prediction" below). For example, if the device reports
   `supports_mesh` and the config has
   `mesh_shaders: Optional`, the predicted capabilities have
   `mesh_shaders: true`. If the config has
   `mesh_shaders: Disabled`, the predicted capabilities have
   `mesh_shaders: false` regardless of device support.
5. Call `G::select_variant()` with the device's queue family
   information and the predicted capabilities. Returns the
   index of the best compatible variant, or
   `Err(Vec<VariantRejection>)` with per-variant rejection
   reasons if none is viable.
6. Create the device with the selected variant's dispatcher
   descriptors and the config's extensions. Assert that the
   actual `DeviceCapabilities`
   returned by device creation match the predicted
   capabilities — a mismatch is a hard panic (see "Capability
   prediction" for rationale).
7. Destructure `DeviceResources` to extract `resource_manager`,
   `capabilities`, and `dispatchers`. Call
   `G::from_dispatchers(variant, dispatchers)` to build the
   typed dispatcher state.
8. Resolve the swapchain config against the selected device's
   `SurfaceDetails` and the provided `extent` (see "Swapchain
   config resolution" below). If `resolve_swapchain_config`
   returns `ZeroExtent`, propagate it as
   `GpuInitError::ZeroExtent` — the caller should defer
   initialization until the window is visible and retry.
   Otherwise, create the swapchain with the resolved settings.
9. Return `GpuContext` with everything bundled.

### Swapchain config resolution

Both `initialize` and `recreate_swapchain` resolve the user's
`SwapchainConfig` against `SurfaceDetails` using the same pure
function:

```rust
pub fn resolve_swapchain_config(
    config: &SwapchainConfig,
    surface: &SurfaceDetails,
    extent: Extent2D<u32>,
) -> Result<ResolvedSwapchainConfig, GpuInitError>
```

Resolution rules:
- **Format**: must be present in `surface.supported_formats`.
  If not, return `GpuInitError::UnsupportedFormat`.
- **Present mode**: use `config.present_mode` if present in
  `surface.present_modes`, otherwise fall back to `Fifo`.
- **Image count**: clamp `config.image_count` to
  `[surface.min_image_count, surface.max_image_count]` (where
  `max_image_count == 0` means no upper limit).
- **Extent**: check for zero first — if either dimension of
  `extent` is zero (e.g., window is minimized), return
  `GpuInitError::ZeroExtent` before clamping. Then clamp
  `extent` to `[surface.min_extent, surface.max_extent]`.
- **Usage**: validated against `surface.supported_usage`. If
  `config.usage` contains flags not present in
  `surface.supported_usage`, return
  `GpuInitError::UnsupportedUsage`.

`ResolvedSwapchainConfig` contains the final negotiated values
and is used directly to build `SwapchainCreateDesc`:

```rust
pub struct ResolvedSwapchainConfig {
    pub format: ImageFormat,
    pub present_mode: PresentMode,
    pub image_count: u32,
    pub extent: Extent2D<u32>,
    pub usage: ImageUsage,
}
```

This function is pure and unit-testable without a live GPU.

### Device selection

Device selection is a pure function, testable without a live
GPU:

```rust
pub fn select_device(
    devices: &[DeviceDetails],
    extensions: &DeviceExtensions,
) -> Result<usize, Vec<DeviceRejection>>
```

Selection rules:
1. Skip devices without `surface_details` (no presentation
   support). Record a `DeviceRejection` with
   `reason: NoSurfaceSupport`.
2. Skip devices that do not support any extension marked
   `Required` in the config. For each unsupported required
   extension, record a `DeviceRejection` with
   `reason: MissingRequiredExtension("extension_name")`.
3. Rank remaining devices by type: Discrete > Integrated >
   Virtual > CPU.
4. Break ties by driver enumeration order (index in the input
   slice).
5. Return the index of the best device, or
   `Err(Vec<DeviceRejection>)` if all devices were skipped.

```rust
pub struct DeviceRejection {
    pub device_name: String,
    pub device_id: DeviceId,
    pub reason: DeviceRejectionReason,
}

pub enum DeviceRejectionReason {
    /// Device does not support surface presentation.
    NoSurfaceSupport,
    /// Device does not support a required extension.
    MissingRequiredExtension(&'static str),
}

pub struct VariantRejection {
    pub variant: &'static str,
    pub reason: RejectionReason,
}

pub enum RejectionReason {
    /// The device's queue families cannot satisfy this
    /// variant's dispatcher requirements.
    IncompatibleQueueFamilies,
    /// A required extension is not enabled in
    /// `DeviceCapabilities`.
    MissingExtension(&'static str),
}
```

### Capability prediction

Both `initialize` (step 4) and the backend's `create_device`
must agree on which capabilities are enabled. To prevent
divergence, both paths use the same pure function:

```rust
pub fn predict_capabilities(
    device: &DeviceDetails,
    extensions: &DeviceExtensions,
) -> DeviceCapabilities
```

**Precondition**: this function should be called on the device
selected by `select_device`. For a `Required` extension on an
unsupported device, it returns `false` — but `select_device`
rejects such devices before this point, so the `Required +
unsupported` case is unreachable in normal flow.

Takes `&DeviceDetails` directly — its existing `supports_*`
fields provide the feature support information needed for
prediction. No separate `DeviceFeatures` type is required.

For each capability, the result is `true` if and only if:
- The device reports support for the underlying feature
  (e.g., `device.supports_mesh`), **and**
- The corresponding `DeviceExtensions` field is not `Disabled`.

This function is the single source of truth for capability
determination. The backend's `create_device` implementation
must call this function (not reimplement the logic) to produce
the `DeviceCapabilities` it returns in `DeviceResources`.
`DeviceResources<A>` must include a
`pub capabilities: DeviceCapabilities` field for this purpose
(in addition to its existing `resource_manager` and
`dispatchers` fields). The assert in `initialize` step 6
exists as a safety net — if it ever fires, there is a code
path that bypasses `predict_capabilities`.

### Queue family matching: `can_satisfy_dispatchers`

Variant selection needs to determine whether a device's queue
families can accommodate a set of dispatcher requirements. This
is a public function in `monarch-gpu`, not generated by the
macro:

```rust
pub fn can_satisfy_dispatchers(
    queue_families: &[QueueFamilyInfo],
    requirements: &[DispatchCapabilities],
) -> bool
```

```rust
pub struct QueueFamilyInfo {
    /// Bitflags of capabilities this family supports.
    pub capabilities: DispatchCapabilities,
    /// Number of queues available in this family.
    pub queue_count: u32,
    /// Whether this family supports presentation to the
    /// target surface.
    pub supports_present: bool,
}
```

**Note on `Present`**: `Present` in `DispatchCapabilities` is
not a real Vulkan queue capability — it is a sentinel flag that
triggers a `supports_present` check on the queue family. The
function masks out `Present` before the bitflags superset check
and separately verifies `supports_present == true` when the
dispatcher requests `Present`. This dual representation keeps
the `DispatcherDesc` API simple (one bitflags field) while
correctly modeling the Vulkan surface/queue relationship.

**Capability matching**: a queue family satisfies a dispatcher's
requirements if the family's capabilities are a superset of the
dispatcher's requested capabilities. `Present` is not a Vulkan
queue flag — it comes from per-family surface support queries
(`vkGetPhysicalDeviceSurfaceSupportKHR`), so `QueueFamilyInfo`
carries it as a separate `supports_present` field. When
checking whether a family satisfies a dispatcher that requests
`Present`, the family must have `supports_present == true` in
addition to covering all other requested capabilities.

**Algorithm**: the function determines whether a valid
assignment of dispatchers to queue families exists, respecting
queue count limits. Multiple dispatchers may share a queue
family as long as the family's `queue_count` is not exceeded.

`can_satisfy_dispatchers` uses backtracking search to find a
valid assignment of dispatchers to queue families:

1. Build a usage count array with one entry per queue family,
   initialized to zero.
2. A queue family is compatible with a dispatcher requirement
   if: its non-`Present` capabilities are a superset of the
   requirement's non-`Present` capabilities (mask out `Present`
   before the bitflags superset check), and if `Present` is
   requested, the family has `supports_present == true`, and
   its current usage count is below `queue_count`.
3. Recursively assign each dispatcher to a compatible queue
   family. If assignment of any later dispatcher fails,
   backtrack and try the next compatible family for the
   current dispatcher.
4. If all dispatchers are assigned, return `true`.
5. If all possibilities are exhausted, return `false`.

Dispatcher and queue family counts are both single-digit in
practice (1-3 dispatchers, 2-5 families), so the backtracking
search space is tiny and effectively free. Unlike a greedy
heuristic, backtracking guarantees that if a valid assignment
exists, it will be found — regardless of dispatcher declaration
order.

This is the same assignment logic used by `create_device` to
actually allocate queues, ensuring that `can_satisfy_dispatchers`
returning `true` guarantees `create_device` will succeed for
that dispatcher configuration.

### Error type

```rust
pub enum GpuInitError {
    /// Instance creation failed (e.g., Vulkan not available).
    InstanceCreation(Box<dyn Error>),
    /// Surface creation failed.
    SurfaceCreation(Box<dyn Error>),
    /// No physical device found with surface presentation support.
    /// Contains one `DeviceRejection` per enumerated device
    /// explaining why it was skipped.
    NoSuitableDevice(Vec<DeviceRejection>),
    /// Device creation failed.
    DeviceCreation(Box<dyn Error>),
    /// No GpuState variant is compatible with the device's queue
    /// families and enabled extensions. Contains one
    /// `VariantRejection` per variant explaining why it was
    /// skipped (e.g., missing queue family, unsupported extension).
    NoViableVariant(Vec<VariantRejection>),
    /// Requested swapchain format is not supported by the surface.
    UnsupportedFormat(ImageFormat),
    /// Requested image usage flags are not supported by the
    /// surface.
    UnsupportedUsage(ImageUsage),
    /// Window extent is zero in at least one dimension (e.g.,
    /// minimized). Caller should defer swapchain creation until
    /// the window is visible.
    ZeroExtent,
    /// Swapchain creation failed.
    SwapchainCreation(Box<dyn Error>),
}
```

## The `GpuState` trait

```rust
pub trait GpuState: Sized {
    /// The graphics API this state is bound to.
    type Api: gpu::Api;

    /// Return candidate dispatcher configurations in priority
    /// order (best first). For a struct, this returns a single
    /// element.
    fn gpu_descs() -> Vec<DispatcherConfig>;

    /// Select the best viable variant given the device's queue
    /// family information and predicted capabilities.
    /// Returns the index into the Vec returned by `gpu_descs()`,
    /// or a Vec of rejection reasons (one per variant) if no
    /// variant is compatible.
    ///
    /// This is a pure function suitable for unit testing without
    /// a live GPU.
    fn select_variant(
        queue_families: &[QueueFamilyInfo],
        capabilities: &DeviceCapabilities,
    ) -> Result<usize, Vec<VariantRejection>>;

    /// Construct the typed state from the selected variant and
    /// the dispatchers that monarch-gpu created. `variant` is
    /// the index into the Vec returned by `gpu_descs()`. For a
    /// struct, `variant` is always 0.
    ///
    /// Takes only the dispatchers — `initialize` destructures
    /// `DeviceResources` itself, keeping `resource_manager` and
    /// `capabilities` for `GpuContext`.
    fn from_dispatchers(
        variant: usize,
        dispatchers: Vec<<Self::Api as gpu::Api>::Dispatcher>,
    ) -> Self;
}

/// Dispatcher layout for one configuration variant.
pub struct DispatcherConfig {
    pub dispatchers: Vec<DispatcherDesc>,
}
```

The trait lives in `monarch-gpu` (not the macros crate), since
it references monarch-gpu types. The macros crate generates impls
of this trait.

## Attribute reference

### Variant-level attributes (enums only)

#### `#[gpu(priority = N, requires(...))]`

Sets the priority rank and optional extension requirements for
an enum variant.

- **`priority = N`** (required): lower numbers are higher
  priority — `select_variant` prefers `priority = 1` over
  `priority = 2`, and so on.
- **`requires(...)`** (optional): comma-separated list of
  extension names the variant needs. The variant is skipped if
  any required extension is not enabled (i.e., not present in
  `DeviceCapabilities`).

```rust
#[gpu(priority = 1, requires(mesh_shaders))]
DedicatedTransfer { ... },

#[gpu(priority = 2)]
SingleQueue { ... },
```

Valid extension names: `mesh_shaders`. More will be added as
monarch-gpu gains support for additional optional extensions.

Every variant must have an explicit `#[gpu(priority = N)]`
attribute. The macro rejects duplicate priority values and
unrecognized extension names at compile time.

### Field-level attributes

#### `#[dispatcher(...)]`

Marks a field as a dispatcher. The field type must be
`A::Dispatcher`.

```rust
#[dispatcher(Graphics | Compute | Present, priority = High)]
pub graphics: A::Dispatcher,
```

- **Capabilities** (required): one or more of `Graphics`,
  `Compute`, `Transfer`, `Present`, combined with `|`.
- **`priority`** (optional): `High`, `Medium`, or `Low`.
  Defaults to `Medium`.

Dispatchers are created in field declaration order. The macro
generates `from_dispatchers()` to assign `dispatchers[0]`
to the first dispatcher field, `dispatchers[1]` to the second,
and so on.

## Generated code

### Struct form

For this input:

```rust
#[derive(GpuState)]
struct MyGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Present, priority = High)]
    pub graphics: A::Dispatcher,

    #[dispatcher(Transfer, priority = Low)]
    pub transfer: A::Dispatcher,
}
```

The macro generates approximately:

```rust
impl<A: gpu::Api> gpu::GpuState for MyGpu<A> {
    type Api = A;

    fn gpu_descs() -> Vec<gpu::DispatcherConfig> {
        vec![gpu::DispatcherConfig {
            dispatchers: vec![
                gpu::types::DispatcherDesc {
                    capabilities: gpu::types::DispatchCapabilities::Graphics
                        | gpu::types::DispatchCapabilities::Compute
                        | gpu::types::DispatchCapabilities::Present,
                    priority: gpu::types::Priority::High,
                },
                gpu::types::DispatcherDesc {
                    capabilities: gpu::types::DispatchCapabilities::Transfer,
                    priority: gpu::types::Priority::Low,
                },
            ],
        }]
    }

    fn select_variant(
        queue_families: &[gpu::QueueFamilyInfo],
        _capabilities: &gpu::DeviceCapabilities,
    ) -> Result<usize, Vec<gpu::VariantRejection>> {
        // Struct form: single variant, check queue families.
        if can_satisfy_dispatchers(queue_families, &[
            gpu::types::DispatchCapabilities::Graphics
                | gpu::types::DispatchCapabilities::Compute
                | gpu::types::DispatchCapabilities::Present,
            gpu::types::DispatchCapabilities::Transfer,
        ]) {
            Ok(0)
        } else {
            Err(vec![gpu::VariantRejection {
                variant: "MyGpu",
                reason: gpu::RejectionReason::IncompatibleQueueFamilies,
            }])
        }
    }

    fn from_dispatchers(
        variant: usize,
        dispatchers: Vec<A::Dispatcher>,
    ) -> Self {
        assert_eq!(variant, 0, "GpuState: struct has exactly one variant");
        assert_eq!(
            dispatchers.len(), 2,
            "GpuState: expected 2 dispatchers, got {}",
            dispatchers.len(),
        );
        let mut dispatchers = dispatchers.into_iter();
        Self {
            graphics: dispatchers.next().unwrap(),
            transfer: dispatchers.next().unwrap(),
        }
    }
}
```

### Enum form

For this input:

```rust
#[derive(GpuState)]
enum MyGpu<A: gpu::Api> {
    #[gpu(priority = 1, requires(mesh_shaders))]
    DedicatedTransfer {
        #[dispatcher(Graphics | Compute | Present, priority = High)]
        graphics: A::Dispatcher,

        #[dispatcher(Transfer, priority = Low)]
        transfer: A::Dispatcher,
    },

    #[gpu(priority = 2)]
    SingleQueue {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}
```

The macro generates approximately:

```rust
impl<A: gpu::Api> gpu::GpuState for MyGpu<A> {
    type Api = A;

    fn gpu_descs() -> Vec<gpu::DispatcherConfig> {
        // Sorted by priority (ascending — lower number = higher priority)
        vec![
            // priority = 1: DedicatedTransfer
            gpu::DispatcherConfig {
                dispatchers: vec![
                    gpu::types::DispatcherDesc {
                        capabilities: gpu::types::DispatchCapabilities::Graphics
                            | gpu::types::DispatchCapabilities::Compute
                            | gpu::types::DispatchCapabilities::Present,
                        priority: gpu::types::Priority::High,
                    },
                    gpu::types::DispatcherDesc {
                        capabilities: gpu::types::DispatchCapabilities::Transfer,
                        priority: gpu::types::Priority::Low,
                    },
                ],
            },
            // priority = 2: SingleQueue
            gpu::DispatcherConfig {
                dispatchers: vec![
                    gpu::types::DispatcherDesc {
                        capabilities: gpu::types::DispatchCapabilities::Graphics
                            | gpu::types::DispatchCapabilities::Compute
                            | gpu::types::DispatchCapabilities::Transfer
                            | gpu::types::DispatchCapabilities::Present,
                        priority: gpu::types::Priority::Medium,
                    },
                ],
            },
        ]
    }

    fn select_variant(
        queue_families: &[gpu::QueueFamilyInfo],
        capabilities: &gpu::DeviceCapabilities,
    ) -> Result<usize, Vec<gpu::VariantRejection>> {
        // Check each variant in priority order.
        // For each: verify required extensions are enabled,
        // then verify queue families can satisfy all dispatchers.
        let mut rejections = Vec::new();

        // priority = 1: DedicatedTransfer
        if !capabilities.mesh_shaders {
            rejections.push(gpu::VariantRejection {
                variant: "DedicatedTransfer",
                reason: gpu::RejectionReason::MissingExtension("mesh_shaders"),
            });
        } else if !can_satisfy_dispatchers(queue_families, &[
            gpu::types::DispatchCapabilities::Graphics
                | gpu::types::DispatchCapabilities::Compute
                | gpu::types::DispatchCapabilities::Present,
            gpu::types::DispatchCapabilities::Transfer,
        ]) {
            rejections.push(gpu::VariantRejection {
                variant: "DedicatedTransfer",
                reason: gpu::RejectionReason::IncompatibleQueueFamilies,
            });
        } else {
            return Ok(0);
        }

        // priority = 2: SingleQueue
        if !can_satisfy_dispatchers(queue_families, &[
            gpu::types::DispatchCapabilities::Graphics
                | gpu::types::DispatchCapabilities::Compute
                | gpu::types::DispatchCapabilities::Transfer
                | gpu::types::DispatchCapabilities::Present,
        ]) {
            rejections.push(gpu::VariantRejection {
                variant: "SingleQueue",
                reason: gpu::RejectionReason::IncompatibleQueueFamilies,
            });
        } else {
            return Ok(1);
        }

        Err(rejections)
    }

    fn from_dispatchers(
        variant: usize,
        dispatchers: Vec<A::Dispatcher>,
    ) -> Self {
        match variant {
            0 => {
                assert_eq!(
                    dispatchers.len(), 2,
                    "GpuState: DedicatedTransfer expects 2 dispatchers, \
                     got {}",
                    dispatchers.len(),
                );
                let mut dispatchers = dispatchers.into_iter();
                Self::DedicatedTransfer {
                    graphics: dispatchers.next().unwrap(),
                    transfer: dispatchers.next().unwrap(),
                }
            }
            1 => {
                assert_eq!(
                    dispatchers.len(), 1,
                    "GpuState: SingleQueue expects 1 dispatcher, \
                     got {}",
                    dispatchers.len(),
                );
                let mut dispatchers = dispatchers.into_iter();
                Self::SingleQueue {
                    main: dispatchers.next().unwrap(),
                }
            }
            _ => panic!(
                "GpuState: invalid variant index {}, \
                 MyGpu has 2 variants",
                variant,
            ),
        }
    }
}
```

## Full usage example

```rust
use monarch_gpu as gpu;
use gpu::{GpuState, GpuConfig, SwapchainConfig};
use gpu::types::*;

#[derive(GpuState)]
enum MyGpu<A: gpu::Api> {
    // Best case: dedicated transfer queue + mesh shaders
    #[gpu(priority = 1, requires(mesh_shaders))]
    DedicatedTransfer {
        #[dispatcher(Graphics | Compute | Present, priority = High)]
        graphics: A::Dispatcher,

        #[dispatcher(Transfer, priority = Low)]
        transfer: A::Dispatcher,
    },

    // Fallback: single queue, no special features
    #[gpu(priority = 2)]
    SingleQueue {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // ... create window with winit ...

    // mesh_shaders is Optional — enable if supported, don't
    // fail if not. The DedicatedTransfer variant's
    // requires(mesh_shaders) gates whether that variant is
    // selected.
    let config = GpuConfig {
        application_name: "My Game".into(),
        swapchain: SwapchainConfig {
            present_mode: PresentMode::Mailbox,
            ..Default::default()
        },
        extensions: DeviceExtensions {
            mesh_shaders: ExtensionPreference::Optional,
        },
        ..Default::default()
    };

    let size = window.inner_size();
    let extent = Extent2D { width: size.width, height: size.height };

    let mut ctx = gpu::initialize::<gpu::VulkanApi, MyGpu<gpu::VulkanApi>>(
        &config,
        extent,
        &window,
    )?;

    // Each variant guarantees its features are available —
    // no runtime capability checks needed inside the match
    match &ctx.gpu {
        MyGpu::DedicatedTransfer { graphics, transfer } => {
            let upload_cmd = transfer.begin_command_buffer()?;
            // ... async upload on dedicated transfer queue ...

            let draw_cmd = graphics.begin_command_buffer()?;
            // ... mesh shader draw calls ...
        }
        MyGpu::SingleQueue { main } => {
            let cmd = main.begin_command_buffer()?;
            // ... traditional vertex pipeline ...
        }
    }

    Ok(())
}
```

## Error handling

### Compile-time (macro)

- **Struct form**: at least one `#[dispatcher(...)]` field exists
- **Enum form**: every variant has `#[gpu(priority = N)]`, no
  duplicate priorities, and every variant has at least one
  `#[dispatcher(...)]` field
- All dispatcher fields have type `A::Dispatcher`
- Capability, priority, and extension identifiers are valid
- Enum variants use named fields (not tuple or unit variants)

### Runtime

`from_dispatchers()` asserts:
- The `variant` index is in bounds
- The dispatcher count matches the selected variant's field count

These asserts catch integration bugs (mismatched variant index,
wrong config used for device creation), not user errors.

`initialize` returns `GpuInitError` — see the "Error type"
section for the full variant list. The capability prediction
assert in step 6 is a deliberate panic (invariant violation,
not a runtime failure) — see "Capability prediction" for
rationale.

## Testing

All selection and resolution functions (`select_device`,
`predict_capabilities`, `can_satisfy_dispatchers`,
`resolve_swapchain_config`, `select_variant`) are pure
functions testable without a live GPU by constructing input
values directly.

### Compile-time (macro)

Use `trybuild` compile-fail tests for each macro error case:
- Missing `#[gpu(priority)]` on an enum variant
- Duplicate priority values
- Unrecognized extension names in `requires(...)`
- Tuple or unit enum variants
- No `#[dispatcher(...)]` fields
- Wrong field type (not `A::Dispatcher`)

Each compile-fail test includes a `.stderr` snapshot verifying
the error message names the offending attribute or field and
points to the correct source span.

Use macro expansion snapshot tests (e.g., `macrotest`) to verify
generated `GpuState` impls match expected output for both struct
and enum forms.

### Runtime (device selection)

Test cases:

- Single discrete GPU is selected
- Discrete preferred over integrated
- Device without `surface_details` is skipped with
  `NoSurfaceSupport` rejection
- Device without required extension support is skipped with
  `MissingRequiredExtension` rejection
- All devices skipped returns `Err(Vec<DeviceRejection>)`
- Tie between same device type resolved by enumeration order

### Runtime (capability prediction)

Test cases:

- `Optional` extension + device supports it = capability
  enabled
- `Optional` extension + device does not support it =
  capability disabled
- `Disabled` extension + device supports it = capability
  disabled
- `Required` extension + device supports it = capability
  enabled
- `Required` extension + device does not support it =
  capability disabled (device rejected by `select_device`
  before this point, but `predict_capabilities` itself
  returns `false`)

### Runtime (queue family matching)

Test cases:

- Single family with sufficient queue count for all
  dispatchers
- Two dispatchers assigned to two different families with
  distinct capabilities
- Two dispatchers sharing one family when queue count allows
- Dispatcher requesting `Present` matched only to families
  with `supports_present == true`
- Transfer-only family consumed by transfer dispatcher before
  general-purpose family (specificity ordering)
- Single queue family with `queue_count = 1` and two
  dispatchers returns `false`
- No family supports requested capabilities returns `false`

### Runtime (variant selection)

Test cases:

- Single queue family supporting all capabilities
- Multiple queue families (e.g., graphics+compute vs.
  transfer-only)
- Queue family that cannot satisfy a variant's dispatchers
- Extension requirements met vs. not met
- Priority ordering (higher-priority variant selected when
  multiple are viable)
- No viable variant returns `Err(Vec<VariantRejection>)` with
  correct rejection reasons per variant

### Runtime (from_dispatchers)

Unit tests for `from_dispatchers` with:
- Correct variant index and dispatcher count
- Incorrect variant index (asserts panic)
- Wrong dispatcher count (asserts panic)

These require `DeviceResources` to be constructible in tests.

### Runtime (swapchain config resolution)

Test cases:

- Supported format passes through
- Unsupported format returns `UnsupportedFormat` error
- Supported present mode passes through
- Unsupported present mode falls back to `Fifo`
- Image count clamped to `min_image_count` when too low
- Image count clamped to `max_image_count` when too high
- Image count uncapped when `max_image_count == 0`
- Extent clamped to surface min/max range
- Zero extent returns `ZeroExtent` error
- Unsupported usage flags return `UnsupportedUsage` error

### Runtime (swapchain recreation)

Test cases (via mock backend):

- Recreate after resize produces correct extent
- Changed present mode falls back to `Fifo` if unsupported
- Zero extent returns `ZeroExtent` error

### Integration (initialize)

The `A: Api` trait is generic and mock-friendly — all
associated types (`Instance`, `Surface`, `ResourceManager`,
`Swapchain`, `Dispatcher`, `CommandBuffer`) can be stubbed
with in-memory implementations without a live GPU. A `MockApi`
backend provides configurable stubs for integration testing.

**`MockApi` configurability**: use a builder pattern to
configure the mock per-test: device count, device types,
per-device queue families, feature support flags, and surface
details (formats, present modes, extent limits). Named fixture
functions (`mock_discrete_gpu()`, `mock_integrated_gpu()`,
etc.) cover common configurations; the builder handles edge
cases.

`MockApi` must also support `query_surface_details` (the
`Instance` trait method used by `recreate_swapchain`) with
configurable return values, so swapchain recreation tests can
simulate changed surface capabilities between calls.

Test cases:

- Smoke test: `initialize` with default config and a mock
  window handle produces a valid `GpuContext`
- Device selection: mock multiple devices, verify the correct
  one is selected
- Required extension rejection: mock a device missing a
  required extension, verify `NoSuitableDevice` with
  `MissingRequiredExtension` reason
- Variant selection: mock queue families that force fallback
  to a lower-priority variant
- Error paths: mock a device with no surface support, verify
  `NoSuitableDevice` is returned
- Swapchain resolution: mock surface details with constrained
  limits, verify resolved config
- Capability prediction assert: mock backend returns
  intentionally mismatched `DeviceCapabilities`, verify panic
  (`#[should_panic]`)

The mock backend lives in a `#[cfg(test)]` module within
`monarch-gpu` and is not part of the public API.

## Future extensions

The attribute pattern is extensible. If monarch-gpu gains new
init-time, multi-instance resources, they can be added as new
field-level attributes without breaking existing types. For
example, if pipeline caches or allocator pools become
configurable, they follow the same pattern:

```rust
#[derive(GpuState)]
struct MyGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Present)]
    pub main: A::Dispatcher,

    // Hypothetical future field types:
    // #[allocator_pool(size = "256MB", strategy = BuddySystem)]
    // pub upload_pool: A::AllocatorPool,
}
```

Enum variants can also differ in non-dispatcher resources if
needed — each variant is a self-contained configuration.

## Tradeoffs

### Derive macro vs. plain builder

A proc macro is the most expensive abstraction in Rust — harder
to debug, slower to compile, and more complex to maintain than
a plain function. For the struct case (single dispatcher
topology), a generic helper function would suffice.

We use a macro because:
- The enum fallback case — generating `select_variant` match
  arms, priority sorting, extension checks, and per-variant
  `from_dispatchers` destructuring — is mechanical and
  error-prone to write by hand.
- The project already has a derive macro for `VertexFormat` in
  `monarch-rendering-macros`, so the pattern and infrastructure
  are established.
- The struct case is trivial for the macro to handle and
  benefits from the same named-field-to-dispatcher mapping.

The cost is compile-time overhead and the need for good
diagnostic error messages from the macro (bad macro errors are
a significant usability problem).

### Enum variants couple topology and features

Enum variants represent complete hardware profiles — each
variant is a (queue topology, required extensions) pair. This
means topology and feature requirements are coupled: if you
want mesh shaders with both a single-queue and dual-queue
topology, you need separate variants for each combination.

We accept this because:
- The primary axis of variation is queue topology. Feature
  requirements via `requires(...)` are secondary and optional.
- In practice, hardware tiers tend to correlate — GPUs with
  mesh shaders also tend to have dedicated transfer queues.
- The combinatorial problem is bounded by the small number of
  meaningful queue topologies (typically 2-3) and optional
  features.

If the combinatorial cost becomes a real problem, features
could be separated from topology in a future revision (e.g.,
a `#[features(...)]` attribute on the type itself, orthogonal
to per-variant topology).

### Predicted capabilities vs. post-creation capabilities

Variant selection uses *predicted* capabilities — derived from
`DeviceDetails` feature support flags filtered by
`GpuConfig.extensions` — rather than the actual
`DeviceCapabilities` returned after device creation.

This is necessary to avoid a chicken-and-egg problem: device
creation needs the selected variant's dispatcher descriptors,
but variant selection needs to know which extensions are
enabled. By predicting capabilities from pre-creation data, we
can select the variant first, then create the device with the
correct dispatcher layout.

See "Capability prediction" for how both paths share a single
source of truth and the assertion safety net.

### All-or-nothing `initialize` function

`initialize` bundles the entire setup (instance, surface,
device, variant selection, swapchain) into one call. This means
callers cannot intervene at intermediate steps — no device
selection UI, no multi-window setup, no headless contexts.

We accept this because:
- The step-by-step API remains available for advanced use
  cases. `initialize` targets the common case.
- Bundling eliminates boilerplate for the 80% case without
  preventing the 20% case.
- `GpuContext` exposes all fields as `pub`, so callers can
  reach into the internals when needed (e.g., manual swapchain
  recreation is possible even without the helper method).

### Format is strict, present mode and image count are lenient

`SwapchainConfig` treats format as required (fail if
unsupported) but present mode and image count as preferences
(fallback/clamp silently).

Format is strict because the wrong color space (e.g., SRGB vs
UNORM) changes rendering output in ways that are visually
broken — silent fallback would hide a real problem. Present
mode and image count affect performance and latency but not
correctness, so graceful degradation is appropriate.

### `variant: usize` index in `from_dispatchers`

`from_dispatchers` takes a `usize` variant index rather
than a type-safe token. This is the same index-based pattern
the design eliminates for dispatchers. However, the risk is
lower: the index is produced by `select_variant` and consumed
by `from_dispatchers`, both generated by the same macro
invocation. The user never touches it. The assert in
`from_dispatchers` catches any internal mismatch
immediately. For additional safety, the generated code should
include a `debug_assert!` or comment at each match arm
identifying the expected variant name — this catches
off-by-one bugs when two variants have the same dispatcher
count (where the dispatcher count assert alone would not
detect a swap).

An alternative (returning closures from `gpu_descs`) would
eliminate the index but complicate the trait signature and make
`select_variant` harder to separate as a pure testable
function.

Note: this works cleanly because enum variants currently only
contain dispatchers. If future extensions add stateful
per-variant data (e.g., allocator pool configs that differ
between variants), the `from_dispatchers` destructuring
may need revisiting. The macro validation and assertions are
sufficient guardrails for now.

## Implementation plan

### Step 1: New types in `monarch-gpu`

Create `crates/gpu/src/types/init.rs`, add `pub mod init` to
`types/mod.rs`.

Define:
- `QueueFamilyInfo` — per-queue-family capabilities, count,
  and present support
- `DispatcherConfig` — dispatcher layout + required extensions
  for one variant
- `SwapchainConfig` — with preference semantics, plus `Default`
- `GpuConfig` — application config, plus `Default`
- `ResolvedSwapchainConfig` — validated/clamped swapchain
  settings (distinct type, not alias)
- `GpuInitError` — error enum with `thiserror`
- `GpuContext<G>` — returned by `initialize`

No logic, just types. Compile check is sufficient.

### Step 2: `GpuState` trait and core functions

Create `crates/gpu/src/init.rs`, add `pub mod init` to
`lib.rs` with re-exports.

Define the `GpuState` trait (three methods: `gpu_descs`,
`select_variant`, `from_dispatchers`).

Implement `resolve_swapchain_config` — the pure function that
negotiates `SwapchainConfig` against `SurfaceDetails`. Unit
tests:
- Format supported / unsupported
- Present mode supported / fallback to Fifo
- Image count clamped low / high / uncapped

Implement `can_satisfy_dispatchers` — checks whether queue
families can satisfy a set of dispatcher capability
requirements, respecting queue counts and present support.
Unit tests:
- Single family satisfies single dispatcher
- Two dispatchers matched to different families
- Same family serves two dispatchers when `queue_count >= 2`
- Insufficient queues returns false
- Present requires `can_present: true`

Implement `predict_capabilities` — takes `&DeviceDetails` and
`&DeviceExtensions`, returns `DeviceCapabilities`. Unit tests
for all extension preference combinations.

Implement `select_device` — ranks `DeviceDetails` by type,
filters for presentation support and required extensions. Unit
tests with synthetic `DeviceDetails`.

### Step 3: Populate `QueueFamilyInfo` in device enumeration

Modify `crates/gpu/src/types/device.rs` — add
`queue_families: Vec<QueueFamilyInfo>` to `DeviceDetails`.

Modify `crates/gpu/src/vulkan/instance.rs` — during
`enumerate_devices`, build `QueueFamilyInfo` entries from the
existing queue family iteration (which already queries
capabilities and present support per family).

The existing boolean `supports_*` fields on `DeviceDetails`
are derivable from `queue_families` but are intentionally
maintained as convenience accessors. They remain the primary
way to check aggregate device capabilities without iterating
queue families, and are used by `predict_capabilities`.

### Step 4: Implement `initialize` and `recreate_swapchain`

In `crates/gpu/src/init.rs`:

Add `pub capabilities: DeviceCapabilities` to
`DeviceResources<A>`. Update the Vulkan backend's
`create_device` to populate it by calling
`predict_capabilities`.

`initialize`:
1. Create instance, surface
2. Enumerate devices (with surface), select via
   `select_device` (passing `config.extensions`)
3. Predict capabilities via `predict_capabilities`
4. Call `G::select_variant` with queue families + predicted
   capabilities — on `Err`, wrap the returned
   `Vec<VariantRejection>` into `GpuInitError::NoViableVariant`
5. Create device with selected variant's dispatchers
6. Assert actual `DeviceCapabilities` match predicted —
   hard panic on mismatch (driver bug)
7. Call `G::from_dispatchers`
8. Resolve swapchain config against selected device's
   `SurfaceDetails` + provided extent, create swapchain
9. Return `GpuContext`

`GpuContext::recreate_swapchain`:
- Re-query `SurfaceDetails` for the current device (add a
  `query_surface_details` method to the `Instance` trait to
  avoid full re-enumeration)
- Call `resolve_swapchain_config` with provided extent —
  return `ZeroExtent` if minimized
- Create new swapchain with `old_swapchain` set to current
- Update `self.swapchain`

### Step 5: `GpuState` derive macro

In `crates/gpu/macros/`:

Follow the `monarch-rendering-macros` structure:
- `src/parser.rs` — parse struct/enum input, extract
  attributes
- `src/codegen.rs` — generate `GpuState` trait impl
- `src/types.rs` — intermediate representations
- `src/lib.rs` — entry point

The generated code references `monarch_gpu::` paths for all
types and calls `monarch_gpu::init::can_satisfy_dispatchers`
in `select_variant`.

### Step 6: Test the macro

Create `crates/gpu/macros/tests/`:

Compile-fail tests (`trybuild`):
- Missing `#[gpu(priority)]`
- Duplicate priorities
- Unrecognized extension names
- Tuple/unit variants
- No dispatcher fields
- Wrong field type

Expansion tests:
- Struct form: verify `gpu_descs()` returns expected config
- Enum form: verify priority ordering, `select_variant` with
  synthetic inputs, `from_dispatchers` with correct and
  incorrect inputs

### Step 7: Wire up re-exports

Modify `crates/gpu/Cargo.toml` — add `monarch-gpu-macros`
dependency.

Modify `crates/gpu/src/lib.rs` — re-export `GpuState` derive
macro alongside the trait, plus `initialize`, `GpuConfig`,
`SwapchainConfig`, `GpuContext`, `GpuInitError`.

### Step 8: Migrate sponza

Modify `sandbox/sponza/src/main.rs`:
- Define `SponzaGpu` struct with `#[derive(GpuState)]`
- Replace the 5-step init sequence with `gpu::initialize`
- Replace manual swapchain recreation with
  `ctx.recreate_swapchain`
- Update `AppState` to hold `GpuContext` instead of individual
  fields

Build and verify: (1) application starts and renders the
Sponza scene without errors, (2) window resize triggers
`recreate_swapchain` and rendering continues.
