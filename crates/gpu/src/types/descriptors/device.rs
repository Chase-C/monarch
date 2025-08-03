use raw_window_handle::RawDisplayHandle;

use crate::types::{primitives::{DeviceId, DeviceType, VendorId, Priority}, graphics::DispatchCapabilities, surface::SurfaceDetails};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceDetails {
    pub device_name: String,
    pub device_type: DeviceType,
    pub device_id: DeviceId,
    pub vendor_id: VendorId,

    pub supports_graphics: bool,
    pub supports_compute: bool,
    pub supports_transfer: bool,
    pub supports_sparse_binding: bool,

    pub surface_details: Option<SurfaceDetails>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatcherDesc {
    pub capabilities: DispatchCapabilities,
    pub priority: Priority,
}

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCapabilities {
    /// Whether mesh shaders are available and enabled.
    pub mesh_shaders: bool,
}

/// Configuration for creating a graphics device.
/// 
/// This struct consolidates all parameters needed for device creation,
/// providing a cleaner API with sensible defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCreateDesc {
    /// ID of the physical device to use for creating the logical device.
    pub device_id: DeviceId,
    /// Descriptors of command dispatchers to create with the device.
    pub dispatcher_descs: Vec<DispatcherDesc>,
    /// Configuration for optional renderer extensions.
    pub extensions: DeviceExtensions,
}

impl Default for DeviceCreateDesc {
    fn default() -> Self {
        Self {
            device_id: 0,
            dispatcher_descs: Vec::new(),
            extensions: DeviceExtensions::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererCreateDesc<'a> {
    pub application_name: &'a str,
    pub application_version: u32,
    pub raw_display_handle: Option<RawDisplayHandle>,
    pub enable_validation: bool,
}