use bitflags::bitflags;
use raw_window_handle::RawDisplayHandle;
use std::cmp::Ordering;

use crate::types::{
    init::QueueFamilyInfo,
    presentation::SurfaceDetails,
    primitives::{DeviceId, DeviceType, Priority, VendorId},
};

/// Information about a physical graphics device discovered during enumeration.
///
/// This struct contains all the necessary information to identify and evaluate
/// a graphics device for use in rendering. It's returned by `enumerate_devices()`
/// and used to select which device to create a logical device from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceDetails {
    /// Human-readable name of the graphics device (e.g., "NVIDIA GeForce RTX 4090").
    pub device_name: String,
    /// Type of graphics device (discrete GPU, integrated GPU, etc.).
    pub device_type: DeviceType,
    /// Enumeration index for this device.
    pub device_id: DeviceId,
    /// Hardware model identifier reported by the driver.
    pub hardware_device_id: u32,
    /// Graphics vendor identifier (e.g., NVIDIA, AMD, Intel).
    pub vendor_id: VendorId,

    /// Whether this device supports graphics queue operations (rendering, drawing).
    pub supports_graphics: bool,
    /// Whether this device supports compute queue operations (compute shaders).
    pub supports_compute: bool,
    /// Whether this device supports transfer queue operations (memory copies).
    pub supports_transfer: bool,
    /// Whether this device supports sparse resource binding.
    pub supports_sparse_binding: bool,
    /// Whether this device supports mesh shaders.
    pub supports_mesh: bool,

    /// Surface compatibility details if a surface was provided during enumeration.
    /// Contains format support, present modes, and other surface-specific capabilities.
    pub surface_details: Option<SurfaceDetails>,

    /// Per-queue-family information for this device.
    /// Populated during `enumerate_devices` when a surface is provided.
    pub queue_families: Vec<QueueFamilyInfo>,
}

bitflags! {
    /// Bitflags representing the types of work a dispatcher can handle.
    ///
    /// Dispatchers are command execution units that can be configured to handle
    /// different types of GPU work. These flags determine what operations a
    /// dispatcher can perform and are combined using bitwise OR operations.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct DispatchCapabilities: u32 {
        /// No capabilities - placeholder value.
        const None     = 0x0;
        /// Can execute graphics commands (draw calls, render passes).
        const Graphics = 0x1;
        /// Can execute compute shader dispatch commands.
        const Compute  = 0x2;
        /// Can execute memory transfer operations (buffer/image copies).
        const Transfer = 0x4;
        /// Can present rendered frames to a surface/swapchain.
        const Present  = 0x8;
    }
}

impl PartialOrd for DispatchCapabilities {
    fn partial_cmp(
        &self,
        other: &Self,
    ) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DispatchCapabilities {
    fn cmp(
        &self,
        other: &Self,
    ) -> Ordering {
        self.bits().cmp(&other.bits())
    }
}

/// Configuration for creating a command dispatcher.
///
/// Dispatchers are responsible for executing GPU commands and must be configured
/// with the types of work they will handle and their execution priority.
/// Multiple dispatchers can be created with different capabilities to optimize
/// workload distribution across available GPU queues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatcherDesc {
    /// Types of GPU work this dispatcher will handle.
    /// Can be combined using bitwise OR (e.g., `Graphics | Present`).
    pub capabilities: DispatchCapabilities,
    /// Execution priority for this dispatcher's work.
    /// Higher priority dispatchers may get preference during scheduling.
    pub priority: Priority,
}

impl Default for DispatcherDesc {
    fn default() -> Self {
        Self {
            capabilities: DispatchCapabilities::None,
            priority: Priority::Medium,
        }
    }
}

// Extension configuration
/// Preference level for enabling renderer extensions during device creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionPreference {
    /// Do not enable this extension.
    Disabled,
    /// Try to enable this extension, but continue device creation if it's unavailable.
    Optional,
    /// Require this extension - fail device creation if it's not available.
    Required,
}

/// Configuration for optional renderer extensions during device creation.
///
/// Extensions can be configured with different preference levels:
/// - `Disabled`: Do not enable the extension
/// - `Optional`: Try to enable if available, continue without it if not
/// - `Required`: Fail device creation if the extension is not available
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceExtensions {
    /// Mesh shader extension preference.
    /// Defaults to Optional - will try to enable mesh shaders.
    pub mesh_shaders: ExtensionPreference,
}

impl Default for DeviceExtensions {
    fn default() -> Self {
        Self {
            mesh_shaders: ExtensionPreference::Optional,
        }
    }
}

/// Runtime capabilities indicating which optional extensions are actually enabled.
///
/// This structure is populated during device creation based on hardware availability
/// and the requested extensions configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceCapabilities {
    /// Whether mesh shaders are available and enabled.
    pub mesh_shaders: bool,
}

/// Configuration for creating a logical graphics device.
///
/// This struct consolidates all parameters needed for device creation,
/// providing a cleaner API with sensible defaults. The device creation process
/// will establish command queues based on the dispatcher descriptors and enable
/// requested extensions if available on the hardware.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DeviceCreateDesc<'a> {
    /// ID of the physical device to use for creating the logical device.
    /// This should match a `device_id` from `DeviceDetails` returned by `enumerate_devices()`.
    pub device_id: DeviceId,
    /// Descriptors of command dispatchers to create with the device.
    /// Each dispatcher will have dedicated command queues for its specified capabilities.
    pub dispatcher_descs: &'a [DispatcherDesc],
    /// Queue family details from `enumerate_devices`, including surface present support.
    ///
    /// When `None`, the backend queries the families itself and assumes
    /// graphics-capable families can present. That fallback is only suitable
    /// for headless use — present support is per-surface, so pass `Some`
    /// whenever rendering to a surface.
    ///
    /// If `Some`, the families must describe the device named by `device_id`,
    /// including accurate `supports_present` values from surface enumeration.
    pub queue_families: Option<&'a [QueueFamilyInfo]>,
    /// Configuration for optional renderer extensions.
    /// Controls which advanced GPU features to attempt to enable.
    pub extensions: DeviceExtensions,
}

/// Configuration for initializing the graphics renderer.
///
/// This struct contains the essential parameters needed to create the graphics
/// API instance (e.g., Vulkan instance). It's used during the initial setup
/// phase before device enumeration and creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceCreateDesc<'a> {
    /// Name of the application using the renderer.
    /// Used for driver optimizations and debugging information.
    pub application_name: &'a str,
    /// Version number of the application.
    /// Encoded as a single u32 for API compatibility.
    pub application_version: u32,
    /// Platform-specific display handle for creating surfaces.
    /// Required for windowed applications that will present to a surface.
    pub raw_display_handle: Option<RawDisplayHandle>,
    /// Whether to enable API validation layers for debugging.
    /// Should be disabled in release builds for performance.
    pub enable_validation: bool,
}

impl<'a> Default for InstanceCreateDesc<'a> {
    fn default() -> Self {
        Self {
            application_name: "Monarch Application",
            application_version: 1,
            raw_display_handle: None,
            enable_validation: cfg!(debug_assertions),
        }
    }
}
