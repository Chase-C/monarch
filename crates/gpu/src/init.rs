//! GPU initialization: trait, pure functions, and the `initialize` entry point.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::gpu::{Api, Instance};
use crate::types::{
    DeviceCapabilities, DeviceDetails, DeviceExtensions, DeviceId, DeviceRejection, DeviceRejectionReason, DeviceType,
    DispatchCapabilities, DispatcherConfig, ExtensionPreference, Extent2D, GpuConfig, GpuInitError, InstanceCreateDesc,
    PresentMode, QueueFamilyInfo, ResolvedSwapchainConfig, SurfaceDetails, SwapchainConfig, SwapchainCreateDesc,
    VariantRejection,
};

// ---------------------------------------------------------------------------
// GpuState trait
// ---------------------------------------------------------------------------

/// Declares a dispatcher topology for GPU initialization.
///
/// Implement via `#[derive(GpuState)]` on a struct (single topology)
/// or enum (fallback variants ranked by priority). See `crates/gpu/DESIGN.md`.
pub trait GpuState: Sized {
    /// The graphics API this state is bound to.
    type Api: Api;

    /// Return candidate dispatcher configurations in priority order (best first).
    /// Structs return a single element.
    fn gpu_descs() -> Vec<DispatcherConfig>;

    /// Select the best viable variant for the given device.
    ///
    /// Returns the index into `gpu_descs()`, or rejection reasons if
    /// no variant is compatible.
    fn select_variant(
        queue_families: &[QueueFamilyInfo],
        capabilities: &DeviceCapabilities,
    ) -> Result<usize, Vec<VariantRejection>>;

    /// Construct the typed state from the selected variant index and
    /// the dispatchers created by the backend.
    fn from_dispatchers(
        variant: usize,
        dispatchers: Vec<<Self::Api as Api>::Dispatcher>,
    ) -> Self;
}

// ---------------------------------------------------------------------------
// GpuContext
// ---------------------------------------------------------------------------

/// Initialized GPU state returned by [`initialize`].
pub struct GpuContext<G: GpuState> {
    pub state: G,
    pub instance: <G::Api as Api>::Instance,
    pub surface: <G::Api as Api>::Surface,
    pub resource_manager: <G::Api as Api>::ResourceManager,
    pub swapchain: <G::Api as Api>::Swapchain,
    pub capabilities: DeviceCapabilities,
    device_id: DeviceId,
}

impl<G: GpuState> GpuContext<G> {
    /// Recreate the swapchain with new settings and/or size.
    ///
    /// Typically called on window resize or settings change.
    /// Returns `GpuInitError::ZeroExtent` if `extent` is zero in
    /// either dimension — the caller should skip and retry later.
    pub fn recreate_swapchain(
        &mut self,
        config: &SwapchainConfig,
        extent: Extent2D<u32>,
    ) -> Result<(), GpuInitError> {
        let surface_details = self
            .instance
            .query_surface_details(self.device_id, &self.surface)
            .map_err(GpuInitError::SurfaceQuery)?;
        let resolved = resolve_swapchain_config(config, &surface_details, extent)?;
        let old_swapchain = Some(self.swapchain.clone());
        let new_swapchain = self
            .instance
            .create_swapchain(SwapchainCreateDesc {
                resource_manager: self.resource_manager.clone(),
                surface: self.surface.clone(),
                format: resolved.format,
                usage: resolved.usage,
                present_mode: resolved.present_mode,
                image_count: resolved.image_count,
                extent: resolved.extent,
                old_swapchain,
            })
            .map_err(GpuInitError::SwapchainCreation)?;
        self.swapchain = new_swapchain;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// initialize
// ---------------------------------------------------------------------------

/// One-call GPU initialization.
///
/// Creates instance, surface, selects device and variant, creates device
/// and swapchain, and returns everything bundled in a [`GpuContext`].
pub fn initialize<G: GpuState>(
    config: &GpuConfig,
    extent: Extent2D<u32>,
    window: &(impl HasWindowHandle + HasDisplayHandle),
) -> Result<GpuContext<G>, GpuInitError> {
    // 1. Create instance
    let instance = <G::Api as Api>::initialize(InstanceCreateDesc {
        application_name: &config.application_name,
        application_version: config.application_version,
        raw_display_handle: Some(
            window
                .display_handle()
                .map_err(crate::types::InstanceError::WindowHandle)
                .map_err(GpuInitError::InstanceCreation)?
                .as_raw(),
        ),
        enable_validation: config.enable_validation,
    })
    .map_err(GpuInitError::InstanceCreation)?;

    // 2. Create surface
    let surface = instance.create_surface(window).map_err(GpuInitError::SurfaceCreation)?;

    // 3. Enumerate devices and select the best one
    let devices = instance
        .enumerate_devices(Some(&surface))
        .map_err(GpuInitError::DeviceEnumeration)?;
    let device_idx = select_device(&devices, &config.extensions).map_err(GpuInitError::NoSuitableDevice)?;
    let selected = &devices[device_idx];

    // 4. Predict capabilities
    let predicted_caps = predict_capabilities(selected, &config.extensions);

    // 5. Select GpuState variant
    let descs = G::gpu_descs();
    let variant =
        G::select_variant(&selected.queue_families, &predicted_caps).map_err(GpuInitError::NoViableVariant)?;

    // 6. Create device
    let device_resources = instance
        .create_device(crate::types::DeviceCreateDesc {
            device_id: selected.device_id,
            dispatcher_descs: &descs[variant].dispatchers,
            queue_families: Some(&selected.queue_families),
            extensions: config.extensions.clone(),
        })
        .map_err(GpuInitError::DeviceCreation)?;

    assert_eq!(
        device_resources.capabilities, predicted_caps,
        "GpuInit: actual DeviceCapabilities diverged from predicted — \
         this is a bug in predict_capabilities or the backend"
    );

    // 7. Build typed dispatcher state
    let state = G::from_dispatchers(variant, device_resources.dispatchers);

    // 8. Resolve swapchain config and create swapchain
    let surface_details = selected
        .surface_details
        .as_ref()
        .expect("selected device guaranteed to have surface_details by select_device");
    let resolved = resolve_swapchain_config(&config.swapchain, surface_details, extent)?;
    let swapchain = instance
        .create_swapchain(SwapchainCreateDesc {
            resource_manager: device_resources.resource_manager.clone(),
            surface: surface.clone(),
            format: resolved.format,
            usage: resolved.usage,
            present_mode: resolved.present_mode,
            image_count: resolved.image_count,
            extent: resolved.extent,
            old_swapchain: None,
        })
        .map_err(GpuInitError::SwapchainCreation)?;

    // 9. Return GpuContext
    Ok(GpuContext {
        state,
        instance,
        surface,
        resource_manager: device_resources.resource_manager,
        swapchain,
        capabilities: device_resources.capabilities,
        device_id: selected.device_id,
    })
}

// ---------------------------------------------------------------------------
// Pure functions
// ---------------------------------------------------------------------------

pub(crate) fn resolve_extent(
    requested: Extent2D<u32>,
    min: Extent2D<u32>,
    max: Extent2D<u32>,
    current: Extent2D<u32>,
) -> Extent2D<u32> {
    if current.width != u32::MAX {
        current
    } else {
        Extent2D {
            width: requested.width.max(min.width).min(max.width),
            height: requested.height.max(min.height).min(max.height),
        }
    }
}

/// Resolve user swapchain preferences against surface capabilities.
///
/// Pure function, unit-testable without a live GPU.
pub fn resolve_swapchain_config(
    config: &SwapchainConfig,
    surface: &SurfaceDetails,
    extent: Extent2D<u32>,
) -> Result<ResolvedSwapchainConfig, GpuInitError> {
    // Zero extent check first
    if extent.width == 0 || extent.height == 0 {
        return Err(GpuInitError::ZeroExtent);
    }

    // Format must be supported
    if !surface.supported_formats.contains(&config.format) {
        return Err(GpuInitError::UnsupportedFormat(config.format));
    }

    // Usage must be supported
    if !surface.supported_usage.contains(config.usage) {
        return Err(GpuInitError::UnsupportedUsage(config.usage));
    }

    // Present mode: use requested if supported, otherwise Fifo
    let present_mode = if surface.present_modes.contains(&config.present_mode) {
        config.present_mode
    } else {
        PresentMode::Fifo
    };

    // Image count: clamp to surface limits
    let image_count = if surface.max_image_count == 0 {
        // No upper limit
        config.image_count.max(surface.min_image_count)
    } else {
        config
            .image_count
            .max(surface.min_image_count)
            .min(surface.max_image_count)
    };

    let resolved_extent = resolve_extent(extent, surface.min_extent, surface.max_extent, surface.current_extent);

    Ok(ResolvedSwapchainConfig {
        format: config.format,
        present_mode,
        image_count,
        extent: resolved_extent,
        usage: config.usage,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QueueSlot {
    pub(crate) family: u32,
    pub(crate) queue_index: u32,
}

/// Check whether a device's queue families can satisfy a set of dispatcher
/// requirements, respecting queue count limits.
///
/// Uses backtracking search. Pure function, unit-testable without a live GPU.
pub fn can_satisfy_dispatchers(
    queue_families: &[QueueFamilyInfo],
    requirements: &[DispatchCapabilities],
) -> bool {
    assign_dispatcher_queues(queue_families, requirements).is_some()
}

/// Assign each dispatcher requirement a concrete queue, or `None` if the
/// queue families cannot satisfy every requirement at once.
///
/// The returned vector is index-aligned with `requirements`. Queue indices
/// are allocated densely per family (0, 1, ...) in requirements order, so
/// every `(family, queue_index)` pair is unique and below the family's
/// `queue_count`.
/// Requirements containing `Present` only match families with
/// `supports_present`.
///
/// Uses backtracking search. Pure function, unit-testable without a live GPU.
pub(crate) fn assign_dispatcher_queues(
    queue_families: &[QueueFamilyInfo],
    requirements: &[DispatchCapabilities],
) -> Option<Vec<QueueSlot>> {
    let mut usage = vec![0u32; queue_families.len()];
    let mut assignment = Vec::with_capacity(requirements.len());
    backtrack_assign(queue_families, requirements, 0, &mut usage, &mut assignment).then_some(assignment)
}

fn backtrack_assign(
    families: &[QueueFamilyInfo],
    requirements: &[DispatchCapabilities],
    dispatcher_idx: usize,
    usage: &mut [u32],
    assignment: &mut Vec<QueueSlot>,
) -> bool {
    if dispatcher_idx >= requirements.len() {
        return true;
    }

    let required = requirements[dispatcher_idx];
    let required_no_present = required & !DispatchCapabilities::Present;
    let needs_present = required.contains(DispatchCapabilities::Present);

    for (fi, family) in families.iter().enumerate() {
        // Check capability superset (excluding Present)
        if !family.capabilities.contains(required_no_present) {
            continue;
        }
        // Check present support if needed
        if needs_present && !family.supports_present {
            continue;
        }
        // Check queue count
        if usage[fi] >= family.queue_count {
            continue;
        }

        let queue_index = usage[fi];
        usage[fi] += 1;
        assignment.push(QueueSlot {
            family: fi as u32,
            queue_index,
        });
        if backtrack_assign(families, requirements, dispatcher_idx + 1, usage, assignment) {
            return true;
        }
        assignment.pop();
        usage[fi] -= 1;
    }

    false
}

/// Predict `DeviceCapabilities` from device features and extension config.
///
/// Single source of truth — both `initialize` and the backend's `create_device`
/// must use this function. Pure, unit-testable.
pub fn predict_capabilities(
    device: &DeviceDetails,
    extensions: &DeviceExtensions,
) -> DeviceCapabilities {
    DeviceCapabilities {
        mesh_shaders: device.supports_mesh && extensions.mesh_shaders != ExtensionPreference::Disabled,
    }
}

/// Select the best physical device for windowed rendering.
///
/// Filters devices without surface support or missing required extensions,
/// then ranks by device type (Discrete > Integrated > Virtual > CPU).
/// Returns the index into `devices`, or rejection reasons for all devices.
///
/// Pure function, unit-testable without a live GPU.
pub fn select_device(
    devices: &[DeviceDetails],
    extensions: &DeviceExtensions,
) -> Result<usize, Vec<DeviceRejection>> {
    let mut rejections = Vec::new();
    let mut best: Option<(usize, u32)> = None; // (index, rank)

    for (i, device) in devices.iter().enumerate() {
        // Check surface support
        if device.surface_details.is_none() {
            rejections.push(DeviceRejection {
                device_name: device.device_name.clone(),
                device_id: device.device_id,
                reason: DeviceRejectionReason::NoSurfaceSupport,
            });
            continue;
        }

        // Check required extensions
        if let Some(rejection) = check_required_extensions(device, extensions) {
            rejections.push(rejection);
            continue;
        }

        // Rank by device type
        let rank = device_type_rank(device.device_type);
        if best.is_none_or(|(_, best_rank)| rank > best_rank) {
            best = Some((i, rank));
        }
    }

    match best {
        Some((idx, _)) => Ok(idx),
        None => Err(rejections),
    }
}

fn check_required_extensions(
    device: &DeviceDetails,
    extensions: &DeviceExtensions,
) -> Option<DeviceRejection> {
    if extensions.mesh_shaders == ExtensionPreference::Required && !device.supports_mesh {
        return Some(DeviceRejection {
            device_name: device.device_name.clone(),
            device_id: device.device_id,
            reason: DeviceRejectionReason::MissingRequiredExtension("mesh_shaders"),
        });
    }
    None
}

fn device_type_rank(device_type: DeviceType) -> u32 {
    match device_type {
        DeviceType::Discrete => 4,
        DeviceType::Integrated => 3,
        DeviceType::Virtual => 2,
        DeviceType::CPU => 1,
        DeviceType::Unknown => 0,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ImageFormat, ImageUsage};

    // -- resolve_swapchain_config tests --

    fn test_surface() -> SurfaceDetails {
        SurfaceDetails {
            present_indices: vec![0],
            supported_formats: vec![ImageFormat::B8G8R8A8SRGB, ImageFormat::R8G8B8A8Unorm],
            supported_usage: ImageUsage::ColorAttachment | ImageUsage::TransferDst,
            present_modes: vec![PresentMode::Fifo, PresentMode::Mailbox],
            min_image_count: 2,
            max_image_count: 4,
            min_extent: Extent2D { width: 1, height: 1 },
            max_extent: Extent2D {
                width: 4096,
                height: 4096,
            },
            current_extent: Extent2D {
                width: u32::MAX,
                height: u32::MAX,
            },
        }
    }

    fn default_sc_config() -> SwapchainConfig {
        SwapchainConfig::default()
    }

    #[test]
    fn resolve_supported_format_passes() {
        let result = resolve_swapchain_config(
            &default_sc_config(),
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap().format, ImageFormat::B8G8R8A8SRGB);
    }

    #[test]
    fn resolve_unsupported_format_errors() {
        let config = SwapchainConfig {
            format: ImageFormat::R32G32B32A32Float,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert!(matches!(result, Err(GpuInitError::UnsupportedFormat(_))));
    }

    #[test]
    fn resolve_supported_present_mode_passes() {
        let config = SwapchainConfig {
            present_mode: PresentMode::Mailbox,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert_eq!(result.unwrap().present_mode, PresentMode::Mailbox);
    }

    #[test]
    fn resolve_unsupported_present_mode_falls_back_to_fifo() {
        let config = SwapchainConfig {
            present_mode: PresentMode::Immediate,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert_eq!(result.unwrap().present_mode, PresentMode::Fifo);
    }

    #[test]
    fn resolve_image_count_clamped_low() {
        let config = SwapchainConfig {
            image_count: 1,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert_eq!(result.unwrap().image_count, 2); // min is 2
    }

    #[test]
    fn resolve_image_count_clamped_high() {
        let config = SwapchainConfig {
            image_count: 10,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert_eq!(result.unwrap().image_count, 4); // max is 4
    }

    #[test]
    fn resolve_image_count_uncapped() {
        let mut surface = test_surface();
        surface.max_image_count = 0; // no upper limit
        let config = SwapchainConfig {
            image_count: 100,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &surface,
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert_eq!(result.unwrap().image_count, 100);
    }

    #[test]
    fn resolve_extent_clamped() {
        let result = resolve_swapchain_config(
            &default_sc_config(),
            &test_surface(),
            Extent2D {
                width: 8000,
                height: 8000,
            },
        );
        let resolved = result.unwrap();
        assert_eq!(resolved.extent.width, 4096);
        assert_eq!(resolved.extent.height, 4096);
    }

    #[test]
    fn resolve_fixed_current_extent_overrides_requested_extent() {
        let mut surface = test_surface();
        surface.current_extent = Extent2D {
            width: 1024,
            height: 768,
        };

        let result = resolve_swapchain_config(
            &default_sc_config(),
            &surface,
            Extent2D {
                width: 8000,
                height: 8000,
            },
        );
        let resolved = result.unwrap();
        assert_eq!(resolved.extent.width, 1024);
        assert_eq!(resolved.extent.height, 768);
    }

    #[test]
    fn resolve_zero_extent_errors() {
        let result = resolve_swapchain_config(
            &default_sc_config(),
            &test_surface(),
            Extent2D { width: 0, height: 600 },
        );
        assert!(matches!(result, Err(GpuInitError::ZeroExtent)));
    }

    #[test]
    fn resolve_unsupported_usage_errors() {
        let config = SwapchainConfig {
            usage: ImageUsage::Storage,
            ..default_sc_config()
        };
        let result = resolve_swapchain_config(
            &config,
            &test_surface(),
            Extent2D {
                width: 800,
                height: 600,
            },
        );
        assert!(matches!(result, Err(GpuInitError::UnsupportedUsage(_))));
    }

    // -- can_satisfy_dispatchers tests --

    #[test]
    fn single_family_satisfies_single_dispatcher() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute,
            queue_count: 1,
            supports_present: true,
        }];
        assert!(can_satisfy_dispatchers(&families, &[DispatchCapabilities::Graphics],));
    }

    #[test]
    fn assigns_single_dispatcher_to_first_matching_queue() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute,
            queue_count: 1,
            supports_present: true,
        }];

        let assignment = assign_dispatcher_queues(&families, &[DispatchCapabilities::Graphics]).unwrap();

        assert_eq!(
            assignment,
            vec![QueueSlot {
                family: 0,
                queue_index: 0
            }]
        );
    }

    // Regression: the old greedy assigner could land two dispatchers on the
    // same (family, queue_index) — the same vk::Queue, a data race under
    // unsynchronized submit.
    #[test]
    fn identical_dispatchers_get_distinct_queues() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute,
            queue_count: 2,
            supports_present: true,
        }];
        let requirements = [DispatchCapabilities::Graphics, DispatchCapabilities::Graphics];

        let assignment = assign_dispatcher_queues(&families, &requirements).unwrap();

        assert_eq!(
            assignment,
            vec![
                QueueSlot {
                    family: 0,
                    queue_index: 0
                },
                QueueSlot {
                    family: 0,
                    queue_index: 1
                }
            ]
        );
    }

    #[test]
    fn two_dispatchers_two_families() {
        let families = [
            QueueFamilyInfo {
                capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute,
                queue_count: 1,
                supports_present: true,
            },
            QueueFamilyInfo {
                capabilities: DispatchCapabilities::Transfer,
                queue_count: 1,
                supports_present: false,
            },
        ];
        let requirements = [
            DispatchCapabilities::Graphics | DispatchCapabilities::Present,
            DispatchCapabilities::Transfer,
        ];

        let assignment = assign_dispatcher_queues(&families, &requirements).unwrap();

        assert!(can_satisfy_dispatchers(&families, &requirements));
        assert_eq!(
            assignment,
            vec![
                QueueSlot {
                    family: 0,
                    queue_index: 0
                },
                QueueSlot {
                    family: 1,
                    queue_index: 0
                }
            ]
        );
    }

    #[test]
    fn shared_family_when_queue_count_allows() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics
                | DispatchCapabilities::Compute
                | DispatchCapabilities::Transfer,
            queue_count: 2,
            supports_present: true,
        }];
        let requirements = [
            DispatchCapabilities::Graphics | DispatchCapabilities::Present,
            DispatchCapabilities::Transfer,
        ];

        let assignment = assign_dispatcher_queues(&families, &requirements).unwrap();

        assert!(can_satisfy_dispatchers(&families, &requirements));
        assert_eq!(
            assignment,
            vec![
                QueueSlot {
                    family: 0,
                    queue_index: 0
                },
                QueueSlot {
                    family: 0,
                    queue_index: 1
                }
            ]
        );
    }

    #[test]
    fn present_requires_supports_present() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute,
            queue_count: 2,
            supports_present: false,
        }];
        assert!(!can_satisfy_dispatchers(
            &families,
            &[DispatchCapabilities::Graphics | DispatchCapabilities::Present],
        ));
    }

    #[test]
    fn insufficient_queues_returns_false() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics
                | DispatchCapabilities::Compute
                | DispatchCapabilities::Transfer,
            queue_count: 1,
            supports_present: true,
        }];
        let requirements = [DispatchCapabilities::Graphics, DispatchCapabilities::Compute];

        assert_eq!(assign_dispatcher_queues(&families, &requirements), None);
        assert!(!can_satisfy_dispatchers(&families, &requirements));
    }

    #[test]
    fn no_matching_family_returns_false() {
        let families = [QueueFamilyInfo {
            capabilities: DispatchCapabilities::Transfer,
            queue_count: 4,
            supports_present: false,
        }];
        assert!(!can_satisfy_dispatchers(&families, &[DispatchCapabilities::Graphics],));
    }

    #[test]
    fn backtracking_finds_valid_assignment() {
        // Transfer-only family + general-purpose family.
        // Greedy might assign transfer dispatcher to general first,
        // then fail for graphics. Backtracking finds the right assignment.
        let families = [
            QueueFamilyInfo {
                capabilities: DispatchCapabilities::Graphics
                    | DispatchCapabilities::Compute
                    | DispatchCapabilities::Transfer,
                queue_count: 1,
                supports_present: true,
            },
            QueueFamilyInfo {
                capabilities: DispatchCapabilities::Transfer,
                queue_count: 1,
                supports_present: false,
            },
        ];
        let requirements = [
            DispatchCapabilities::Transfer,
            DispatchCapabilities::Graphics | DispatchCapabilities::Present,
        ];

        let assignment = assign_dispatcher_queues(&families, &requirements).unwrap();

        assert!(can_satisfy_dispatchers(&families, &requirements));
        assert_eq!(
            assignment,
            vec![
                QueueSlot {
                    family: 1,
                    queue_index: 0
                },
                QueueSlot {
                    family: 0,
                    queue_index: 0
                }
            ]
        );
    }

    // -- predict_capabilities tests --

    fn test_device(supports_mesh: bool) -> DeviceDetails {
        DeviceDetails {
            device_name: "Test GPU".into(),
            device_type: DeviceType::Discrete,
            device_id: 0,
            hardware_device_id: 0,
            vendor_id: 0,
            supports_graphics: true,
            supports_compute: true,
            supports_transfer: true,
            supports_sparse_binding: false,
            supports_mesh,
            surface_details: Some(test_surface()),
            queue_families: vec![],
        }
    }

    #[test]
    fn predict_optional_supported() {
        let caps = predict_capabilities(
            &test_device(true),
            &DeviceExtensions {
                mesh_shaders: ExtensionPreference::Optional,
            },
        );
        assert!(caps.mesh_shaders);
    }

    #[test]
    fn predict_optional_unsupported() {
        let caps = predict_capabilities(
            &test_device(false),
            &DeviceExtensions {
                mesh_shaders: ExtensionPreference::Optional,
            },
        );
        assert!(!caps.mesh_shaders);
    }

    #[test]
    fn predict_disabled_even_if_supported() {
        let caps = predict_capabilities(
            &test_device(true),
            &DeviceExtensions {
                mesh_shaders: ExtensionPreference::Disabled,
            },
        );
        assert!(!caps.mesh_shaders);
    }

    #[test]
    fn predict_required_supported() {
        let caps = predict_capabilities(
            &test_device(true),
            &DeviceExtensions {
                mesh_shaders: ExtensionPreference::Required,
            },
        );
        assert!(caps.mesh_shaders);
    }

    #[test]
    fn predict_required_unsupported() {
        let caps = predict_capabilities(
            &test_device(false),
            &DeviceExtensions {
                mesh_shaders: ExtensionPreference::Required,
            },
        );
        assert!(!caps.mesh_shaders);
    }

    // -- select_device tests --

    #[test]
    fn select_single_discrete() {
        let devices = [test_device(false)];
        assert_eq!(select_device(&devices, &DeviceExtensions::default()).unwrap(), 0);
    }

    #[test]
    fn select_discrete_over_integrated() {
        let mut integrated = test_device(false);
        integrated.device_type = DeviceType::Integrated;
        integrated.device_name = "Integrated".into();
        let discrete = test_device(false);
        let devices = [integrated, discrete];
        assert_eq!(select_device(&devices, &DeviceExtensions::default()).unwrap(), 1);
    }

    #[test]
    fn select_skips_no_surface() {
        let mut no_surface = test_device(false);
        no_surface.surface_details = None;
        no_surface.device_name = "Headless".into();
        let devices = [no_surface];
        let err = select_device(&devices, &DeviceExtensions::default()).unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].reason, DeviceRejectionReason::NoSurfaceSupport);
    }

    #[test]
    fn select_skips_missing_required_extension() {
        let device = test_device(false); // does not support mesh
        let devices = [device];
        let err = select_device(
            &devices,
            &DeviceExtensions {
                mesh_shaders: ExtensionPreference::Required,
            },
        )
        .unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(
            err[0].reason,
            DeviceRejectionReason::MissingRequiredExtension("mesh_shaders")
        );
    }

    #[test]
    fn select_all_rejected() {
        let mut a = test_device(false);
        a.surface_details = None;
        a.device_name = "A".into();
        let mut b = test_device(false);
        b.surface_details = None;
        b.device_name = "B".into();
        let devices = [a, b];
        let err = select_device(&devices, &DeviceExtensions::default()).unwrap_err();
        assert_eq!(err.len(), 2);
    }

    #[test]
    fn select_tie_by_enumeration_order() {
        let mut a = test_device(false);
        a.device_name = "First".into();
        let mut b = test_device(false);
        b.device_name = "Second".into();
        let devices = [a, b];
        // Both are discrete — first one wins
        assert_eq!(select_device(&devices, &DeviceExtensions::default()).unwrap(), 0);
    }
}
