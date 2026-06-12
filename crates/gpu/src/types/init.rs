use std::fmt;

use crate::types::{
    DeviceCreationError, InstanceError, SwapchainError,
    device::{DeviceExtensions, DispatchCapabilities, DispatcherDesc},
    presentation::PresentMode,
    primitives::{DeviceId, Extent2D},
    rendering::{ImageFormat, ImageUsage},
};

/// Per-queue-family information populated during device enumeration.
///
/// Used by [`can_satisfy_dispatchers`](crate::init::can_satisfy_dispatchers)
/// and [`GpuState::select_variant`](crate::init::GpuState::select_variant)
/// to determine whether a device's queue families can accommodate a
/// dispatcher topology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueFamilyInfo {
    /// Bitflags of capabilities this family supports.
    /// Does **not** include `Present` — use `supports_present` instead.
    pub capabilities: DispatchCapabilities,
    /// Number of queues available in this family.
    pub queue_count: u32,
    /// Whether this family supports presentation to the target surface.
    pub supports_present: bool,
}

/// Dispatcher layout for one configuration variant.
///
/// Returned by [`GpuState::gpu_descs`](crate::init::GpuState::gpu_descs).
/// Each element in the vec corresponds to one variant (structs have exactly one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatcherConfig {
    pub dispatchers: Vec<DispatcherDesc>,
}

/// User-intent swapchain configuration.
///
/// Preferences are resolved against [`SurfaceDetails`](crate::types::SurfaceDetails) by
/// [`resolve_swapchain_config`](crate::init::resolve_swapchain_config).
/// Format is strict (fail if unsupported); present mode and image count
/// are lenient (fallback/clamp silently).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapchainConfig {
    /// Required swapchain format — creation fails if unsupported.
    pub format: ImageFormat,
    /// Preferred present mode. Falls back to `Fifo` if unsupported.
    pub present_mode: PresentMode,
    /// Preferred minimum image count. Clamped to surface limits.
    pub image_count: u32,
    /// Required image usage flags.
    pub usage: ImageUsage,
}

impl Default for SwapchainConfig {
    fn default() -> Self {
        Self {
            format: ImageFormat::B8G8R8A8SRGB,
            present_mode: PresentMode::Fifo,
            image_count: 2,
            usage: ImageUsage::ColorAttachment,
        }
    }
}

/// Top-level GPU initialization configuration.
///
/// Passed to [`initialize`](crate::init::initialize) along with the
/// window extent and handle. Plain data with sensible defaults —
/// no macro magic needed.
#[derive(Debug, Clone)]
pub struct GpuConfig {
    pub application_name: String,
    pub application_version: u32,
    pub swapchain: SwapchainConfig,
    pub extensions: DeviceExtensions,
    pub enable_validation: bool,
}

impl Default for GpuConfig {
    fn default() -> Self {
        Self {
            application_name: "Monarch Application".into(),
            application_version: 1,
            swapchain: SwapchainConfig::default(),
            extensions: DeviceExtensions::default(),
            enable_validation: cfg!(debug_assertions),
        }
    }
}

/// Validated and clamped swapchain settings ready for creation.
///
/// Produced by [`resolve_swapchain_config`](crate::init::resolve_swapchain_config)
/// from user preferences and surface capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSwapchainConfig {
    pub format: ImageFormat,
    pub present_mode: PresentMode,
    pub image_count: u32,
    pub extent: Extent2D<u32>,
    pub usage: ImageUsage,
}

/// Explains why a physical device was rejected during device selection.
#[derive(Debug, Clone)]
pub struct DeviceRejection {
    pub device_name: String,
    pub device_id: DeviceId,
    pub reason: DeviceRejectionReason,
}

/// Reason a physical device was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceRejectionReason {
    /// Device does not support surface presentation.
    NoSurfaceSupport,
    /// Device does not support a required extension.
    MissingRequiredExtension(&'static str),
}

/// Explains why a `GpuState` variant was rejected during variant selection.
#[derive(Debug, Clone)]
pub struct VariantRejection {
    pub variant: &'static str,
    pub reason: RejectionReason,
}

/// Reason a `GpuState` variant was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejectionReason {
    /// The device's queue families cannot satisfy this variant's
    /// dispatcher requirements.
    IncompatibleQueueFamilies,
    /// A required extension is not enabled in `DeviceCapabilities`.
    MissingExtension(&'static str),
}

/// Errors that can occur during GPU initialization.
#[derive(Debug, thiserror::Error)]
pub enum GpuInitError {
    /// Instance creation failed (e.g., Vulkan not available).
    #[error("instance creation failed: {0}")]
    InstanceCreation(#[source] InstanceError),

    /// Surface creation failed.
    #[error("surface creation failed: {0}")]
    SurfaceCreation(#[source] InstanceError),

    /// Device enumeration failed.
    #[error("device enumeration failed: {0}")]
    DeviceEnumeration(#[source] InstanceError),

    /// No physical device found that satisfies requirements.
    #[error("no suitable device: {}", format_rejections(.0))]
    NoSuitableDevice(Vec<DeviceRejection>),

    /// Device creation failed.
    #[error("device creation failed: {0}")]
    DeviceCreation(#[source] DeviceCreationError),

    /// No `GpuState` variant is compatible with the device.
    #[error("no viable variant: {}", format_variant_rejections(.0))]
    NoViableVariant(Vec<VariantRejection>),

    /// Requested swapchain format is not supported by the surface.
    #[error("unsupported swapchain format: {0:?}")]
    UnsupportedFormat(ImageFormat),

    /// Requested image usage flags are not supported by the surface.
    #[error("unsupported image usage: {0:?}")]
    UnsupportedUsage(ImageUsage),

    /// Window extent is zero in at least one dimension.
    #[error("window extent is zero — defer swapchain creation until visible")]
    ZeroExtent,

    /// Surface query for swapchain recreation failed.
    #[error("surface query failed: {0}")]
    SurfaceQuery(#[source] InstanceError),

    /// Swapchain creation failed.
    #[error("swapchain creation failed: {0}")]
    SwapchainCreation(#[source] SwapchainError),
}

fn format_rejections(rejections: &[DeviceRejection]) -> String {
    rejections
        .iter()
        .map(|r| format!("{}: {:?}", r.device_name, r.reason))
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_variant_rejections(rejections: &[VariantRejection]) -> String {
    rejections
        .iter()
        .map(|r| format!("{}: {:?}", r.variant, r.reason))
        .collect::<Vec<_>>()
        .join("; ")
}

impl fmt::Display for DeviceRejection {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{} ({:?}): {:?}", self.device_name, self.device_id, self.reason)
    }
}

impl fmt::Display for VariantRejection {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{}: {:?}", self.variant, self.reason)
    }
}
