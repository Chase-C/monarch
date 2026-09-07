use ash::ext::debug_utils;
use ash::ext::descriptor_buffer;
use ash::ext::mesh_shader;
use ash::khr::{
    acceleration_structure, buffer_device_address, deferred_host_operations, dynamic_rendering, surface, swapchain,
    synchronization2, timeline_semaphore,
};
use ash::vk::{self, TaggedStructure as _};

use log::{debug, error, trace, warn};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use slotmap::{DefaultKey, SlotMap};
use smallvec::{SmallVec, smallvec};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::{
    borrow::Cow,
    ffi::{CStr, CString},
    os::raw::c_char,
    sync::{Arc, RwLock, atomic},
};

use crate::{
    Api, DeviceResources, Instance,
    allocate::{Allocator, allocator::AllocatorCreateDesc},
    gpu::ResourceManager,
    init::{assign_dispatcher_queues, resolve_extent},
    types::*,
};

use super::{
    VulkanApi,
    allocate::VulkanAllocator,
    descriptor_buffer::{BindlessDescriptors, DescriptorBufferProperties},
    dispatcher::{DispatcherShared, FRAMES_IN_FLIGHT, FrameSlot, VulkanDispatcher},
    metadata::*,
    resource_manager::VulkanResourceManager,
    surface::{SurfaceShared, VulkanSurface},
    swapchain::{SwapchainImage, SwapchainShared, VulkanSwapchain},
};

const DEFAULT_INDEX_COUNT: usize = 1024 * 256; // ~1MB at 4 bytes per index

pub struct VulkanInstance {
    pub(crate) renderer: Arc<InstanceShared>,
}

pub(crate) struct InstanceShared {
    pub(crate) entry: ash::Entry,
    pub(crate) instance: ash::Instance,
    pub(crate) debug_utils_loader: Option<debug_utils::Instance>,
    pub(crate) debug_callback: Option<vk::DebugUtilsMessengerEXT>,
}

/// Core device handles needed for command recording (hot path).
/// These are all immutable after device creation.
pub(crate) struct DeviceHandles {
    pub(crate) device: ash::Device,
    pub(crate) physical_device: vk::PhysicalDevice,
    pub(crate) pipeline_layout: vk::PipelineLayout,
    pub(crate) descriptor_buffer_ext: descriptor_buffer::Device,
    pub(crate) mesh_shader_ext: Option<mesh_shader::Device>,
}

/// Immutable descriptor buffer configuration cached at device creation.
/// These addresses never change, so they can be read without locks.
#[allow(dead_code)]
pub(crate) struct DescriptorConfig {
    pub(crate) samplers_address: vk::DeviceAddress,
    pub(crate) sampled_images_address: vk::DeviceAddress,
    pub(crate) storage_images_address: vk::DeviceAddress,
    pub(crate) accel_structs_address: Option<vk::DeviceAddress>,
    pub(crate) descriptor_bindings: SmallVec<[(vk::DeviceAddress, vk::BufferUsageFlags); 4]>,
    pub(crate) buffer_indices: SmallVec<[u32; 4]>,
    pub(crate) offsets: SmallVec<[u64; 4]>,
    /// Per-set binding 0 offsets
    pub(crate) sampler_offset: u64,
    pub(crate) sampled_image_offset: u64,
    pub(crate) storage_image_offset: u64,
    pub(crate) accel_struct_offset: u64,
    pub(crate) properties: DescriptorBufferProperties,
}

/// Consolidated device-lifetime state. All device-related state lives here.
pub(crate) struct DeviceContext {
    /// Immutable handles for hot path (no locks needed)
    pub(crate) handles: DeviceHandles,

    /// Immutable descriptor addresses (read without lock)
    pub(crate) descriptor_config: DescriptorConfig,

    /// Shared mutable state (requires locks)
    pub(crate) resources: RwLock<VulkanResources>,

    /// Deferred-destruction queue and the dispatcher timelines that gate it.
    /// Lock ordering: when both are held, `pending_destruction` is acquired
    /// before `dispatcher_timelines`. Readiness queries in `collect_inner`
    /// run under the `pending_destruction` lock so that a dispatcher being
    /// dropped can never destroy a timeline semaphore between an entry's
    /// snapshot being read and its semaphore being queried.
    pub(crate) pending_destruction: Mutex<Vec<PendingDestruction>>,
    pub(crate) dispatcher_timelines: Mutex<Vec<TimelineRef>>,

    /// Allocator and bindless descriptors shared by resource creation and command recording.
    pub(crate) allocator: Arc<RwLock<Allocator<VulkanAllocator>>>,
    pub(crate) descriptors: Arc<RwLock<BindlessDescriptors>>,
    pub(crate) default_index_buffer: OnceLock<Handle<Buffer>>,

    /// Runtime capabilities
    pub(crate) capabilities: DeviceCapabilities,

    /// For cleanup ordering - ensures instance outlives device
    #[allow(dead_code)]
    pub(crate) instance: Arc<InstanceShared>,
}

#[derive(Debug)]
struct QueueDesc {
    capabilities: DispatchCapabilities,
    priority: Priority,
    queue_family: u32,
    queue_index: u32,
}

/// A dispatcher's timeline as seen by the deferred-destruction queue.
///
/// `last_begun_frame` is the highest frame number for which recording has
/// started — i.e. the highest value the timeline is expected to reach. It is
/// deliberately *not* the dispatcher's `frame_number`, which is incremented
/// past the last submitted frame and therefore names a frame that may never
/// be submitted (snapshotting it would block retirement behind any dispatcher
/// that goes idle).
#[derive(Clone)]
pub(crate) struct TimelineRef {
    pub(crate) semaphore: vk::Semaphore,
    pub(crate) last_begun_frame: Arc<AtomicU64>,
    pub(crate) last_submitted_frame: Arc<AtomicU64>,
}

pub(crate) struct PendingDestruction {
    pub(crate) payload: DeferredResource,
    pub(crate) timelines: Vec<(vk::Semaphore, u64)>,
    /// Registry slot to release at retire time. `None` for deferred objects
    /// that are not registry-backed (swapchain views, dispatcher timelines).
    pub(crate) key: Option<DefaultKey>,
}

pub(crate) enum DeferredResource {
    Buffer(BufferMetadata),
    Texture(TextureMetadata),
    Sampler(SamplerMetadata),
    Shader(ShaderMetadata),
    Semaphore(SemaphoreMetadata),
    /// An image view belonging to a replaced swapchain. The image itself is
    /// owned by the swapchain and must not be destroyed here.
    SwapchainView(vk::ImageView),
}

pub(crate) struct VulkanResources {
    pub(crate) buffers: SlotMap<DefaultKey, Option<BufferMetadata>>,
    pub(crate) textures: SlotMap<DefaultKey, Option<TextureMetadata>>,
    pub(crate) samplers: SlotMap<DefaultKey, Option<SamplerMetadata>>,
    pub(crate) shaders: SlotMap<DefaultKey, Option<ShaderMetadata>>,
    pub(crate) semaphores: SlotMap<DefaultKey, Option<SemaphoreMetadata>>,
}

impl Default for VulkanResources {
    fn default() -> Self {
        Self {
            buffers: SlotMap::new(),
            textures: SlotMap::new(),
            samplers: SlotMap::new(),
            shaders: SlotMap::new(),
            semaphores: SlotMap::new(),
        }
    }
}

impl VulkanInstance {
    pub fn initialize(create_desc: InstanceCreateDesc) -> Result<Self, InstanceError> {
        let app_name = CString::new(create_desc.application_name)?;
        let engine_name = CString::new("Monarch")?;

        let app_info = vk::ApplicationInfo::default()
            .application_name(&app_name)
            .application_version(create_desc.application_version)
            .engine_name(&engine_name)
            .engine_version(0)
            .api_version(vk::make_api_version(0, 1, 3, 0));

        let layer_names = if create_desc.enable_validation {
            vec![CString::new("VK_LAYER_KHRONOS_validation")?]
        } else {
            Vec::new()
        };

        let layers_names_raw: Vec<*const c_char> = layer_names.iter().map(|raw_name| raw_name.as_ptr()).collect();

        let mut extension_names = if let Some(handle) = create_desc.raw_display_handle {
            ash_window::enumerate_required_extensions(handle)
                .map_err(InstanceError::WindowSystemExtensions)?
                .to_vec()
        } else {
            Vec::new()
        };

        if create_desc.enable_validation {
            extension_names.push(debug_utils::NAME.as_ptr());
        }

        let create_flags = if cfg!(any(target_os = "macos", target_os = "ios")) {
            vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR
        } else {
            vk::InstanceCreateFlags::default()
        };

        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_layer_names(&layers_names_raw)
            .enabled_extension_names(&extension_names)
            .flags(create_flags);

        let entry = ash::Entry::linked();
        let instance = unsafe { entry.create_instance(&create_info, None)? };

        let (debug_utils_loader, debug_callback) = if create_desc.enable_validation {
            let debug_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                .message_severity(
                    vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                        | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                        | vk::DebugUtilsMessageSeverityFlagsEXT::INFO,
                )
                .message_type(
                    vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                        | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                        | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
                )
                .pfn_user_callback(Some(vulkan_debug_callback));

            let loader = debug_utils::Instance::load(&entry, &instance);
            let callback = unsafe { loader.create_debug_utils_messenger(&debug_info, None)? };
            (Some(loader), Some(callback))
        } else {
            (None, None)
        };

        Ok(VulkanInstance {
            renderer: Arc::new(InstanceShared {
                entry,
                instance,
                debug_utils_loader,
                debug_callback,
            }),
        })
    }

    fn validate_device_extensions(
        instance: &ash::Instance,
        physical_device: vk::PhysicalDevice,
        required_extensions: &[*const i8],
    ) -> Result<(), DeviceCreationError> {
        let available_extensions = unsafe {
            instance
                .enumerate_device_extension_properties(physical_device)
                .map_err(|source| DeviceCreationError::ExtensionEnumeration { source })?
        };

        let available_extension_names: Vec<String> = available_extensions
            .iter()
            .map(|ext| {
                unsafe { CStr::from_ptr(ext.extension_name.as_ptr()) }
                    .to_string_lossy()
                    .to_string()
            })
            .collect();

        let mut missing_extensions = Vec::new();

        for &required_ext_ptr in required_extensions {
            let required_ext_name = unsafe { CStr::from_ptr(required_ext_ptr) }
                .to_string_lossy()
                .to_string();

            if !available_extension_names.contains(&required_ext_name) {
                missing_extensions.push(required_ext_name);
            }
        }

        if !missing_extensions.is_empty() {
            if missing_extensions.len() == 1 {
                return Err(DeviceCreationError::MissingExtension {
                    extension: missing_extensions.into_iter().next().unwrap(),
                });
            } else {
                return Err(DeviceCreationError::MissingExtensions {
                    extensions: missing_extensions,
                });
            }
        }

        Ok(())
    }

    #[allow(dead_code)]
    fn _validate_device_features(
        instance: &ash::Instance,
        physical_device: vk::PhysicalDevice,
    ) -> Result<(), DeviceCreationError> {
        let mut missing_features = Vec::new();

        // Check basic features
        let basic_features = unsafe { instance.get_physical_device_features(physical_device) };
        if basic_features.shader_clip_distance == 0 {
            missing_features.push("shaderClipDistance".to_string());
        }
        if basic_features.sampler_anisotropy == 0 {
            missing_features.push("samplerAnisotropy".to_string());
        }

        // Check extended features using features2
        let mut mesh_shader_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
        let mut buffer_device_address_features = vk::PhysicalDeviceBufferDeviceAddressFeatures::default();
        let mut dynamic_rendering_features = vk::PhysicalDeviceDynamicRenderingFeatures::default();
        let mut synchronization2_features = vk::PhysicalDeviceSynchronization2Features::default();

        let mut features2 = vk::PhysicalDeviceFeatures2::default()
            .push(&mut mesh_shader_features)
            .push(&mut buffer_device_address_features)
            .push(&mut dynamic_rendering_features)
            .push(&mut synchronization2_features);

        unsafe {
            instance.get_physical_device_features2(physical_device, &mut features2);
        }

        // Check mesh shader features
        if mesh_shader_features.mesh_shader == 0 {
            missing_features.push("meshShader".to_string());
        }
        if mesh_shader_features.task_shader == 0 {
            missing_features.push("taskShader".to_string());
        }

        // Check buffer device address feature
        if buffer_device_address_features.buffer_device_address == 0 {
            missing_features.push("bufferDeviceAddress".to_string());
        }

        // Check dynamic rendering feature
        if dynamic_rendering_features.dynamic_rendering == 0 {
            missing_features.push("dynamicRendering".to_string());
        }

        // Check synchronization2 feature
        if synchronization2_features.synchronization2 == 0 {
            missing_features.push("synchronization2".to_string());
        }

        if !missing_features.is_empty() {
            if missing_features.len() == 1 {
                return Err(DeviceCreationError::MissingFeature {
                    feature: missing_features.into_iter().next().unwrap(),
                });
            } else {
                return Err(DeviceCreationError::MissingFeatures {
                    features: missing_features,
                });
            }
        }

        Ok(())
    }
}

impl Instance for VulkanInstance {
    type A = VulkanApi;

    fn create_surface<W: HasWindowHandle + HasDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<VulkanSurface, InstanceError> {
        let surface_factory = ash_window::SurfaceFactory::new(
            &self.renderer.entry,
            &self.renderer.instance,
            window_handle
                .display_handle()
                .map_err(InstanceError::WindowHandle)?
                .as_raw(),
        )?;
        let surface = unsafe {
            surface_factory.create_surface(
                window_handle
                    .window_handle()
                    .map_err(InstanceError::WindowHandle)?
                    .as_raw(),
                None,
            )?
        };

        Ok(VulkanSurface {
            shared: Arc::new(SurfaceShared {
                _renderer: Arc::clone(&self.renderer),
                surface_loader: surface::Instance::load(&self.renderer.entry, &self.renderer.instance),
                surface,
            }),
        })
    }

    fn enumerate_devices(
        &self,
        surface: Option<&VulkanSurface>,
    ) -> Result<Vec<DeviceDetails>, InstanceError> {
        let physical_devices = unsafe { self.renderer.instance.enumerate_physical_devices()? };

        let details = physical_devices
            .iter()
            .enumerate()
            .map(|(device_index, device)| unsafe {
                let device_properties = self.renderer.instance.get_physical_device_properties(*device);

                let queue_families = self
                    .renderer
                    .instance
                    .get_physical_device_queue_family_properties(*device);

                // Check mesh shader support
                let mut mesh_shader_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
                let mut features2 = vk::PhysicalDeviceFeatures2::default().push(&mut mesh_shader_features);

                self.renderer
                    .instance
                    .get_physical_device_features2(*device, &mut features2);

                let supports_mesh = mesh_shader_features.mesh_shader != 0;
                let surface_details = if let Some(surface) = surface {
                    let formats = surface
                        .shared
                        .surface_loader
                        .get_physical_device_surface_formats(*device, surface.shared.surface)
                        .map_err(|source| InstanceError::SurfaceQuery { source })?;
                    let capabilities = surface
                        .shared
                        .surface_loader
                        .get_physical_device_surface_capabilities(*device, surface.shared.surface)
                        .map_err(|source| InstanceError::SurfaceQuery { source })?;
                    let present_modes = surface
                        .shared
                        .surface_loader
                        .get_physical_device_surface_present_modes(*device, surface.shared.surface)
                        .map_err(|source| InstanceError::SurfaceQuery { source })?;

                    let mut present_indices = Vec::new();
                    for (idx, _) in queue_families.iter().enumerate() {
                        let supports_surface = surface
                            .shared
                            .surface_loader
                            .get_physical_device_surface_support(*device, idx as u32, surface.shared.surface)
                            .map_err(|source| InstanceError::SurfaceQuery { source })?;

                        if supports_surface {
                            present_indices.push(idx as u32);
                        }
                    }

                    Some(SurfaceDetails {
                        present_indices,
                        supported_formats: formats.iter().map(|format| format.format.into()).collect(),
                        supported_usage: capabilities.supported_usage_flags.into(),
                        present_modes: present_modes.iter().map(|mode| (*mode).into()).collect(),
                        min_image_count: capabilities.min_image_count,
                        max_image_count: capabilities.max_image_count,
                        min_extent: capabilities.min_image_extent.into(),
                        max_extent: capabilities.max_image_extent.into(),
                        current_extent: capabilities.current_extent.into(),
                    })
                } else {
                    None
                };

                let device_name: String = device_properties
                    .device_name
                    .iter()
                    .map(|&c| c as u8 as char)
                    .take_while(|&c| c != '\0')
                    .collect();

                // Build QueueFamilyInfo before moving surface_details
                let queue_family_info: Vec<QueueFamilyInfo> = queue_families
                    .iter()
                    .enumerate()
                    .map(|(idx, qf)| QueueFamilyInfo {
                        capabilities: qf.queue_flags.into(),
                        queue_count: qf.queue_count,
                        supports_present: surface_details
                            .as_ref()
                            .map(|sd| sd.present_indices.contains(&(idx as u32)))
                            .unwrap_or(false),
                    })
                    .collect();

                Ok(DeviceDetails {
                    device_name,
                    device_type: device_properties.device_type.into(),
                    device_id: device_index as DeviceId,
                    hardware_device_id: device_properties.device_id,
                    vendor_id: device_properties.vendor_id,

                    supports_graphics: queue_families
                        .iter()
                        .any(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS)),
                    supports_compute: queue_families
                        .iter()
                        .any(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE)),
                    supports_transfer: queue_families
                        .iter()
                        .any(|q| q.queue_flags.contains(vk::QueueFlags::TRANSFER)),
                    supports_sparse_binding: queue_families
                        .iter()
                        .any(|q| q.queue_flags.contains(vk::QueueFlags::SPARSE_BINDING)),
                    supports_mesh,

                    surface_details,
                    queue_families: queue_family_info,
                })
            })
            .collect::<Result<Vec<_>, InstanceError>>()?;

        Ok(details)
    }

    fn create_device(
        &self,
        create_desc: DeviceCreateDesc,
    ) -> Result<DeviceResources<Self::A>, DeviceCreationError> {
        let DeviceCreateDesc {
            device_id,
            dispatcher_descs,
            queue_families,
            extensions,
        } = create_desc;

        let physical_devices = unsafe { self.renderer.instance.enumerate_physical_devices()? };
        let physical_device = physical_devices
            .get(device_id as usize)
            .ok_or(DeviceCreationError::InvalidDeviceId { device_id })?;

        let queue_family_properties = unsafe {
            self.renderer
                .instance
                .get_physical_device_queue_family_properties(*physical_device)
        };

        let fallback_queue_families;
        let queue_families = if let Some(queue_families) = queue_families {
            // The assignment below feeds family/queue indices straight into
            // vkCreateDevice, so families that don't describe this device are
            // undefined behavior — caller bug, not a runtime failure.
            assert_eq!(
                queue_families.len(),
                queue_family_properties.len(),
                "queue families in DeviceCreateDesc do not match device {device_id}: family count differs"
            );
            for (index, (provided, actual)) in queue_families.iter().zip(&queue_family_properties).enumerate() {
                assert_eq!(
                    provided.queue_count, actual.queue_count,
                    "queue family {index} in DeviceCreateDesc does not match device {device_id}: queue count differs"
                );
                assert_eq!(
                    provided.capabilities,
                    DispatchCapabilities::from(actual.queue_flags),
                    "queue family {index} in DeviceCreateDesc does not match device {device_id}: capabilities differ"
                );
            }
            // `supports_present` is per-surface and cannot be re-validated here
            // without a surface handle; callers must pass values from
            // `enumerate_devices` with the target surface.
            queue_families
        } else {
            // Present support is per-surface and unknowable without one;
            // assume graphics-capable families can present (headless fallback).
            fallback_queue_families = queue_family_properties
                .iter()
                .map(|info| {
                    let capabilities: DispatchCapabilities = info.queue_flags.into();
                    QueueFamilyInfo {
                        capabilities,
                        queue_count: info.queue_count,
                        supports_present: capabilities.contains(DispatchCapabilities::Graphics),
                    }
                })
                .collect::<Vec<_>>();
            &fallback_queue_families
        };
        let requirements = dispatcher_descs
            .iter()
            .map(|desc| desc.capabilities)
            .collect::<Vec<_>>();
        let queue_slots = assign_dispatcher_queues(queue_families, &requirements).ok_or(
            DeviceCreationError::NoViableQueueAssignment {
                requirements: requirements.clone(),
            },
        )?;

        let dispatch_queues = dispatcher_descs
            .iter()
            .zip(queue_slots.iter())
            .map(|(desc, slot)| {
                if desc.capabilities.contains(DispatchCapabilities::Present) {
                    debug_assert!(
                        queue_families[slot.family as usize].supports_present,
                        "Present dispatcher assigned to queue family {} without surface present support",
                        slot.family
                    );
                }
                QueueDesc {
                    capabilities: desc.capabilities,
                    priority: desc.priority,
                    queue_family: slot.family,
                    queue_index: slot.queue_index,
                }
            })
            .collect::<Vec<_>>();

        let mut queue_priorities = vec![Vec::<f32>::new(); queue_families.len()];
        for queue in &dispatch_queues {
            let priorities = &mut queue_priorities[queue.queue_family as usize];
            // The assigner allocates queue indices densely per family, in
            // dispatcher order, so each index lands exactly at the tail.
            assert_eq!(priorities.len(), queue.queue_index as usize);
            priorities.push(queue.priority.value());
        }

        let queue_create_infos = queue_priorities
            .iter()
            .enumerate()
            .filter(|(_, priorities)| !priorities.is_empty())
            .map(|(idx, priorities)| {
                vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(idx as _)
                    .queue_priorities(priorities)
            })
            .collect::<Vec<_>>();

        // Required extensions - these must be available for device creation to succeed
        let required_extensions = vec![
            buffer_device_address::NAME.as_ptr(),
            descriptor_buffer::NAME.as_ptr(),
            dynamic_rendering::NAME.as_ptr(),
            swapchain::NAME.as_ptr(),
            synchronization2::NAME.as_ptr(),
            timeline_semaphore::NAME.as_ptr(),
        ];

        Self::validate_device_extensions(&self.renderer.instance, *physical_device, &required_extensions)?;

        // Check availability of optional extensions and update flags accordingly
        let available_extensions = unsafe {
            self.renderer
                .instance
                .enumerate_device_extension_properties(*physical_device)
                .map_err(|source| DeviceCreationError::ExtensionEnumeration { source })?
        };

        let available_extension_names: Vec<String> = available_extensions
            .iter()
            .map(|ext| {
                unsafe { CStr::from_ptr(ext.extension_name.as_ptr()) }
                    .to_string_lossy()
                    .to_string()
            })
            .collect();

        // Check mesh shader availability and update enable flag
        let mesh_shader_name = unsafe { CStr::from_ptr(mesh_shader::NAME.as_ptr()) }
            .to_string_lossy()
            .to_string();

        // Handle mesh shader extension based on preference
        let mesh_shader_available = available_extension_names.contains(&mesh_shader_name);
        let enable_mesh_shaders = match extensions.mesh_shaders {
            ExtensionPreference::Disabled => false,
            ExtensionPreference::Optional => {
                if mesh_shader_available {
                    debug!("Mesh shader extension available and enabled (optional)");
                    true
                } else {
                    debug!("Mesh shader extension requested as optional but not available on this device");
                    false
                }
            },
            ExtensionPreference::Required => {
                if mesh_shader_available {
                    debug!("Mesh shader extension available and enabled (required)");
                    true
                } else {
                    return Err(DeviceCreationError::MissingExtension {
                        extension: mesh_shader_name,
                    });
                }
            },
        };

        // Check acceleration structure availability (optional extension)
        // VK_KHR_acceleration_structure requires VK_KHR_deferred_host_operations
        let accel_struct_name = unsafe { CStr::from_ptr(acceleration_structure::NAME.as_ptr()) }
            .to_string_lossy()
            .to_string();
        let deferred_host_ops_name = unsafe { CStr::from_ptr(deferred_host_operations::NAME.as_ptr()) }
            .to_string_lossy()
            .to_string();
        let accel_struct_available = available_extension_names.contains(&accel_struct_name);
        let deferred_host_ops_available = available_extension_names.contains(&deferred_host_ops_name);
        let enable_acceleration_structures = accel_struct_available && deferred_host_ops_available;
        if enable_acceleration_structures {
            debug!("Acceleration structure extension available and enabled");
        } else if accel_struct_available {
            debug!("Acceleration structure extension available but missing dependency VK_KHR_deferred_host_operations");
        } else {
            debug!("Acceleration structure extension not available on this device");
        }

        // Build final extension list
        let mut device_extension_names_raw = required_extensions;
        if enable_mesh_shaders {
            device_extension_names_raw.push(mesh_shader::NAME.as_ptr());
        }
        if enable_acceleration_structures {
            device_extension_names_raw.push(acceleration_structure::NAME.as_ptr());
            device_extension_names_raw.push(deferred_host_operations::NAME.as_ptr());
        }

        let features = vk::PhysicalDeviceFeatures::default()
            .shader_clip_distance(true)
            .sampler_anisotropy(true);

        let mut mesh_shader_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default()
            .mesh_shader(true)
            .task_shader(true);

        let mut acceleration_structure_feature =
            vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default().acceleration_structure(true);

        let mut descriptor_buffer_feature =
            vk::PhysicalDeviceDescriptorBufferFeaturesEXT::default().descriptor_buffer(true);

        let mut vulkan_11_features = vk::PhysicalDeviceVulkan11Features::default().shader_draw_parameters(true);

        let mut vulkan_12_features = vk::PhysicalDeviceVulkan12Features::default()
            .buffer_device_address(true)
            .draw_indirect_count(true)
            .scalar_block_layout(true)
            .timeline_semaphore(true)
            .descriptor_indexing(true)
            .descriptor_binding_partially_bound(true)
            .shader_storage_image_array_non_uniform_indexing(true)
            .runtime_descriptor_array(true);

        let mut vulkan_13_features = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(true)
            .synchronization2(true)
            .maintenance4(true);

        // Build device create info with conditional feature chaining
        let mut device_create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_create_infos)
            .enabled_extension_names(&device_extension_names_raw)
            .enabled_features(&features)
            .push(&mut descriptor_buffer_feature)
            .push(&mut vulkan_11_features)
            .push(&mut vulkan_12_features)
            .push(&mut vulkan_13_features);

        // Only add mesh shader features if the extension is enabled
        if enable_mesh_shaders {
            device_create_info = device_create_info.push(&mut mesh_shader_features);
        }

        // Only add acceleration structure features if the extension is enabled
        if enable_acceleration_structures {
            device_create_info = device_create_info.push(&mut acceleration_structure_feature);
        }

        let device = unsafe {
            self.renderer
                .instance
                .create_device(*physical_device, &device_create_info, None)
                .map_err(|source| DeviceCreationError::VulkanDeviceCreation { source })?
        };

        let _memory_properties = unsafe {
            self.renderer
                .instance
                .get_physical_device_memory_properties(*physical_device)
        };

        // Load mesh shader extension only if it was enabled
        let mesh_shader_ext = if enable_mesh_shaders {
            Some(mesh_shader::Device::load(&self.renderer.instance, &device))
        } else {
            None
        };

        // Load descriptor buffer extension and query properties
        let descriptor_buffer_ext = descriptor_buffer::Device::load(&self.renderer.instance, &device);
        let descriptor_buffer_props = DescriptorBufferProperties::build(
            &self.renderer.instance,
            &device,
            *physical_device,
            enable_acceleration_structures,
        )
        .map_err(DeviceCreationError::DescriptorBuffer)?;

        debug!("Descriptor buffer properties: {:?}", descriptor_buffer_props);

        // Build descriptor set layouts: set 0=samplers, set 1=sampled images, set 2=storage images, set 3=accel structs (optional)
        let mut descriptor_set_layouts = vec![
            descriptor_buffer_props.samplers,
            descriptor_buffer_props.sampled_images,
            descriptor_buffer_props.storage_images,
        ];
        if let Some(accel_layout) = descriptor_buffer_props.acceleration_structures {
            descriptor_set_layouts.push(accel_layout);
        }

        let push_constant_ranges = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::ALL)
            .offset(0)
            .size(128)];

        let pipeline_layout_info = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(&descriptor_set_layouts)
            .push_constant_ranges(&push_constant_ranges);

        let pipeline_layout = unsafe { device.create_pipeline_layout(&pipeline_layout_info, None)? };

        // Create the device handles struct
        let handles = DeviceHandles {
            device,
            physical_device: *physical_device,
            pipeline_layout,
            descriptor_buffer_ext,
            mesh_shader_ext,
        };

        // Create allocator first (needed for descriptors)
        // Note: VulkanAllocator needs to reference device handles, so we create it with raw handles
        let allocator = Arc::new(RwLock::new(Allocator::new(AllocatorCreateDesc {
            device_allocator: VulkanAllocator::new_from_handles(&handles, &self.renderer),
            buffer_device_address: true,
            allocation_sizes: Default::default(),
        })));

        // Create descriptors - this also creates the descriptor buffers
        let descriptors = Arc::new(RwLock::new(
            BindlessDescriptors::new_from_handles(&handles, &allocator, descriptor_buffer_props.clone())
                .map_err(DeviceCreationError::DescriptorBuffer)?,
        ));

        // Extract immutable descriptor config from the created descriptors
        let descriptor_config = {
            let desc = descriptors
                .read()
                .expect("descriptor lock poisoned while extracting config");
            let mut descriptor_bindings = smallvec![
                (
                    desc.samplers.device_address,
                    vk::BufferUsageFlags::SAMPLER_DESCRIPTOR_BUFFER_EXT,
                ),
                (
                    desc.sampled_images.device_address,
                    vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT,
                ),
                (
                    desc.storage_images.device_address,
                    vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT,
                ),
            ];
            let mut buffer_indices = smallvec![0, 1, 2];
            let mut offsets = smallvec![0, 0, 0];
            let accel_structs_address = desc.acceleration_structures.as_ref().map(|a| a.device_address);
            if let Some(address) = accel_structs_address {
                descriptor_bindings.push((address, vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT));
                buffer_indices.push(3);
                offsets.push(0);
            }

            DescriptorConfig {
                samplers_address: desc.samplers.device_address,
                sampled_images_address: desc.sampled_images.device_address,
                storage_images_address: desc.storage_images.device_address,
                accel_structs_address,
                descriptor_bindings,
                buffer_indices,
                offsets,
                sampler_offset: desc.sampler_offset,
                sampled_image_offset: desc.sampled_image_offset,
                storage_image_offset: desc.storage_image_offset,
                accel_struct_offset: desc.accel_struct_offset,
                properties: descriptor_buffer_props,
            }
        };

        // Create the consolidated DeviceContext
        let device_shared = Arc::new(DeviceContext {
            handles,
            descriptor_config,
            resources: RwLock::new(VulkanResources::default()),
            pending_destruction: Mutex::new(Vec::new()),
            dispatcher_timelines: Mutex::new(Vec::new()),
            allocator: allocator.clone(),
            descriptors: descriptors.clone(),
            default_index_buffer: OnceLock::new(),
            capabilities: DeviceCapabilities {
                mesh_shaders: enable_mesh_shaders,
            },
            instance: self.renderer.clone(),
        });

        let mut resource_manager = VulkanResourceManager {
            device: device_shared.clone(),
        };

        let buffer_size = DEFAULT_INDEX_COUNT * std::mem::size_of::<u32>();
        let default_index_buffer = resource_manager.create_buffer(&BufferDesc {
            debug_name: Some("Default Index Buffer"),
            size: buffer_size,
            usage: BufferUsage::Index,
            location: MemoryLocation::CpuToGpu,
            scheme: BufferScheme::Dedicated,
        })?;

        // Create 0, 1, 2, 3...
        let indices: Vec<u32> = (0..DEFAULT_INDEX_COUNT as u32).collect();
        resource_manager.copy_slice_to_buffer(SliceToBufferCopyDesc {
            slice: &indices,
            buffer: default_index_buffer,
            offset: 0,
        })?;
        device_shared
            .default_index_buffer
            .set(default_index_buffer)
            .expect("default index buffer set once");

        let device = &device_shared.handles.device;
        let dispatchers = dispatch_queues
            .iter()
            .map(|slot| {
                let queue = unsafe { device.get_device_queue(slot.queue_family as _, slot.queue_index as _) };
                let frame_slots: [Result<_, DeviceCreationError>; FRAMES_IN_FLIGHT] = std::array::from_fn(|_| {
                    unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }
                        .map(FrameSlot::new)
                        .map_err(DeviceCreationError::Vulkan)
                });

                if frame_slots.iter().any(|res| res.is_err()) {
                    return Err(frame_slots.into_iter().find_map(|res| res.err()).unwrap());
                }

                let timeline = {
                    let mut type_info = vk::SemaphoreTypeCreateInfo::default()
                        .semaphore_type(vk::SemaphoreType::TIMELINE)
                        .initial_value(0);

                    let create_info = vk::SemaphoreCreateInfo::default().push(&mut type_info);
                    unsafe { device.create_semaphore(&create_info, None)? }
                };

                let last_begun_frame = Arc::new(AtomicU64::new(0));
                let last_submitted_frame = Arc::new(AtomicU64::new(0));
                device_shared
                    .dispatcher_timelines
                    .lock()
                    .expect("dispatcher timeline lock poisoned")
                    .push(TimelineRef {
                        semaphore: timeline,
                        last_begun_frame: last_begun_frame.clone(),
                        last_submitted_frame: last_submitted_frame.clone(),
                    });

                Ok(VulkanDispatcher {
                    shared: Arc::new(DispatcherShared {
                        device: device_shared.clone(),
                        frame_number: AtomicU64::new(1),
                        last_begun_frame,
                        last_submitted_frame,
                        timeline,
                        _capabilities: slot.capabilities,
                        _priority: slot.priority,
                        queue,
                        queue_lock: Mutex::new(()),
                        family_index: slot.queue_family,
                        _queue_index: slot.queue_index,
                        frame_slots: frame_slots.map(|res| res.unwrap()),
                        timestamp_valid_bits: queue_family_properties[slot.queue_family as usize].timestamp_valid_bits,
                        timestamp_period: unsafe {
                            self.renderer
                                .instance
                                .get_physical_device_properties(*physical_device)
                                .limits
                                .timestamp_period
                        },
                        latest_timing: Mutex::new(None),
                    }),
                })
            })
            .collect::<Result<Vec<_>, DeviceCreationError>>()?;

        Ok(DeviceResources {
            resource_manager,
            dispatchers,
            capabilities: DeviceCapabilities {
                mesh_shaders: enable_mesh_shaders,
            },
        })
    }

    #[allow(refining_impl_trait)]
    fn create_swapchain(
        &self,
        create_desc: SwapchainCreateDesc<Self::A>,
    ) -> Result<<Self::A as Api>::Swapchain, SwapchainError> {
        let resource_manager = create_desc.resource_manager;
        let surface = create_desc.surface;
        let old_swapchain = create_desc.old_swapchain;

        let surface_formats = unsafe {
            surface
                .shared
                .surface_loader
                .get_physical_device_surface_formats(
                    resource_manager.device.handles.physical_device,
                    surface.shared.surface,
                )
                .map_err(|source| SwapchainError::SurfaceQuery { source })?
        };

        let surface_capabilities = unsafe {
            surface
                .shared
                .surface_loader
                .get_physical_device_surface_capabilities(
                    resource_manager.device.handles.physical_device,
                    surface.shared.surface,
                )
                .map_err(|source| SwapchainError::SurfaceQuery { source })?
        };

        let selected_format = surface_formats
            .iter()
            .find(|format| format.format == create_desc.format.into())
            .expect("Could not find suitable surface format");

        // Clamp image count to surface limits
        let image_count = create_desc.image_count.max(surface_capabilities.min_image_count).min(
            if surface_capabilities.max_image_count == 0 {
                u32::MAX
            } else {
                surface_capabilities.max_image_count
            },
        );

        let image_extent: vk::Extent2D = resolve_extent(
            create_desc.extent,
            surface_capabilities.min_image_extent.into(),
            surface_capabilities.max_image_extent.into(),
            surface_capabilities.current_extent.into(),
        )
        .into();

        let swapchain_loader =
            swapchain::Device::load(&self.renderer.instance, &resource_manager.device.handles.device);
        let swapchain_builder = vk::SwapchainCreateInfoKHR::default()
            .surface(surface.shared.surface)
            .min_image_count(image_count)
            .image_color_space(selected_format.color_space)
            .image_format(create_desc.format.into())
            .image_extent(image_extent)
            .image_usage(create_desc.usage.into())
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(surface_capabilities.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(create_desc.present_mode.into())
            .clipped(true)
            .image_array_layers(1);

        let swapchain_create_info = if let Some(old_swapchain) = old_swapchain.as_ref() {
            swapchain_builder.old_swapchain(old_swapchain.shared.swapchain)
        } else {
            swapchain_builder
        };

        let swapchain = unsafe { swapchain_loader.create_swapchain(&swapchain_create_info, None)? };

        let mut retired_semaphores = Vec::new();
        if let Some(old_swapchain) = old_swapchain.as_ref() {
            let images = old_swapchain
                .shared
                .images
                .write()
                .expect("swapchain images lock poisoned while recreating swapchain");

            // An image still checked out via acquire_image would escape this
            // cleanup and leak its view, semaphore, and texture entry.
            // Recreating mid-frame is a caller bug, so fail loudly in all
            // build profiles rather than leak silently.
            assert_eq!(
                images.len(),
                old_swapchain.shared.image_count,
                "swapchain image checked out during recreation"
            );

            {
                let mut resources = resource_manager
                    .device
                    .resources
                    .write()
                    .expect("resource registry lock poisoned while recreating swapchain");

                for image in images.iter() {
                    let removed = resources.textures.remove(image.image_handle.data()).flatten();
                    debug_assert!(removed.is_some(), "swapchain texture entry missing during recreation");
                }
            }

            for image in images.iter() {
                // Up to FRAMES_IN_FLIGHT frames referencing the old views
                // may still be in flight; let the deletion queue destroy them
                // once every dispatcher timeline passes its current frame.
                resource_manager
                    .device
                    .enqueue_destruction(None, DeferredResource::SwapchainView(image.image_view));

                // `image_rendered` semaphores cannot go through the timeline-
                // keyed queue: they are consumed by vkQueuePresentKHR, and the
                // dispatcher timelines say nothing about when a *present* has
                // retired its wait semaphore. Park them on the new swapchain
                // instead — see `SwapchainShared::retired_semaphores`.
                retired_semaphores.push(image.image_rendered);
            }

            old_swapchain.shared.recreated.store(true, atomic::Ordering::Relaxed);
        }

        let present_images = unsafe { swapchain_loader.get_swapchain_images(swapchain)? };
        let swapchain_images: Vec<_> = present_images
            .iter()
            .enumerate()
            .map(|(idx, image)| {
                let create_view_info = vk::ImageViewCreateInfo::default()
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(create_desc.format.into())
                    .components(vk::ComponentMapping {
                        r: vk::ComponentSwizzle::R,
                        g: vk::ComponentSwizzle::G,
                        b: vk::ComponentSwizzle::B,
                        a: vk::ComponentSwizzle::A,
                    })
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image(*image);

                let image_view = unsafe {
                    resource_manager
                        .device
                        .handles
                        .device
                        .create_image_view(&create_view_info, None)?
                };

                // Allocate handle in registry for swapchain image
                let mut resources = resource_manager
                    .device
                    .resources
                    .write()
                    .expect("resource registry lock poisoned while creating swapchain");

                let key = resources.textures.insert(Some(TextureMetadata {
                    image: *image,
                    image_view,
                    allocation: None, // Swapchain images don't have separate allocations
                    format: create_desc.format.into(),
                    aspect_mask: create_desc.format.aspects().into(),
                    bindless_registered: false,
                    _debug_name: Some(format!("swapchain_image_{}", idx)),
                    swapchain_image: true,
                }));

                let image_rendered = unsafe {
                    resource_manager
                        .device
                        .handles
                        .device
                        .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?
                };

                Ok(SwapchainImage {
                    image: *image,
                    image_handle: Handle::new(key),
                    image_view,
                    image_extent,
                    image_index: idx as _,
                    image_rendered,
                })
            })
            .collect::<Result<Vec<_>, SwapchainError>>()?;

        Ok(VulkanSwapchain {
            shared: Arc::new(SwapchainShared {
                swapchain,
                swapchain_loader,
                device: resource_manager.device.clone(),
                _surface: surface.shared.clone(),
                image_format: create_desc.format.into(),
                image_usage: create_desc.usage.into(),
                image_extent,
                image_count: swapchain_images.len(),
                images: RwLock::new(swapchain_images),
                recreated: atomic::AtomicBool::new(false),
                retired_semaphores,
                present_queues: Mutex::new(Vec::new()),
            }),
        })
    }

    fn query_surface_details(
        &self,
        device_id: DeviceId,
        surface: &VulkanSurface,
    ) -> Result<SurfaceDetails, InstanceError> {
        let physical_devices = unsafe { self.renderer.instance.enumerate_physical_devices()? };
        let physical_device = physical_devices
            .get(device_id as usize)
            .ok_or(InstanceError::InvalidDeviceId { device_id })?;

        unsafe {
            let queue_families = self
                .renderer
                .instance
                .get_physical_device_queue_family_properties(*physical_device);

            let formats = surface
                .shared
                .surface_loader
                .get_physical_device_surface_formats(*physical_device, surface.shared.surface)?;
            let capabilities = surface
                .shared
                .surface_loader
                .get_physical_device_surface_capabilities(*physical_device, surface.shared.surface)?;
            let present_modes = surface
                .shared
                .surface_loader
                .get_physical_device_surface_present_modes(*physical_device, surface.shared.surface)?;

            let mut present_indices = Vec::new();
            for (idx, _) in queue_families.iter().enumerate() {
                if surface.shared.surface_loader.get_physical_device_surface_support(
                    *physical_device,
                    idx as u32,
                    surface.shared.surface,
                )? {
                    present_indices.push(idx as u32);
                }
            }

            Ok(SurfaceDetails {
                present_indices,
                supported_formats: formats.iter().map(|f| f.format.into()).collect(),
                supported_usage: capabilities.supported_usage_flags.into(),
                present_modes: present_modes.iter().map(|m| (*m).into()).collect(),
                min_image_count: capabilities.min_image_count,
                max_image_count: capabilities.max_image_count,
                min_extent: capabilities.min_image_extent.into(),
                max_extent: capabilities.max_image_extent.into(),
                current_extent: capabilities.current_extent.into(),
            })
        }
    }
}

impl Drop for InstanceShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan renderer");
        unsafe {
            if let (Some(loader), Some(callback)) = (&self.debug_utils_loader, self.debug_callback) {
                loader.destroy_debug_utils_messenger(callback, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

impl DeviceContext {
    pub(crate) fn enqueue_destruction(
        &self,
        key: Option<DefaultKey>,
        payload: DeferredResource,
    ) {
        // Snapshot under the pending lock (then the timeline lock, per the
        // documented ordering) so a concurrently dropping dispatcher cannot
        // unregister + destroy its timeline between our snapshot and our push.
        let mut pending = self
            .pending_destruction
            .lock()
            .expect("pending destruction lock poisoned");
        let timelines = self
            .dispatcher_timelines
            .lock()
            .expect("dispatcher timeline lock poisoned")
            .iter()
            .map(|timeline| (timeline.semaphore, timeline.last_begun_frame.load(Ordering::Acquire)))
            .collect();

        pending.push(PendingDestruction {
            payload,
            timelines,
            key,
        });
    }

    pub(crate) fn collect(&self) {
        self.collect_inner(false);
    }

    fn collect_inner(
        &self,
        force: bool,
    ) {
        let ready = {
            let mut pending = self
                .pending_destruction
                .lock()
                .expect("pending destruction lock poisoned");
            if pending.is_empty() {
                return;
            }

            // Query each referenced timeline once per pass. All readiness is
            // evaluated before anything is destroyed: a ready entry may *be* a
            // dispatcher timeline that other entries' snapshots still query.
            let mut counters: SmallVec<[(vk::Semaphore, Option<u64>); 4]> = SmallVec::new();
            if !force {
                for (semaphore, _) in pending.iter().flat_map(|entry| entry.timelines.iter()) {
                    if counters.iter().any(|(known, _)| known == semaphore) {
                        continue;
                    }
                    let value = unsafe {
                        self.handles
                            .device
                            .get_semaphore_counter_value(*semaphore)
                            .inspect_err(|e| warn!("Failed to query timeline for deferred destruction: {:?}", e))
                            .ok()
                    };
                    counters.push((*semaphore, value));
                }
            }

            // Preserve the old partition-based destruction order in case future
            // deferred entries carry parent/child links.
            let ready: SmallVec<[PendingDestruction; 8]> = pending
                .extract_if(.., |entry| {
                    force
                        || entry.timelines.iter().all(|(semaphore, value)| {
                            counters
                                .iter()
                                .find(|(known, _)| known == semaphore)
                                .and_then(|(_, counter)| *counter)
                                .is_some_and(|counter| counter >= *value)
                        })
                })
                .collect();
            ready
        };

        for entry in ready {
            self.destroy_deferred(entry);
        }
    }

    /// Wait for every registered dispatcher to finish submitted work. Used by
    /// teardown paths that are about to destroy objects which submitted frames
    /// may still reference. Begun-but-unsubmitted command buffers are excluded:
    /// if they reference a swapchain, they hold that swapchain alive; if they
    /// do not, they cannot reference the swapchain being dropped.
    pub(crate) fn wait_for_dispatchers(&self) {
        let targets: Vec<(vk::Semaphore, u64)> = self
            .dispatcher_timelines
            .lock()
            .expect("dispatcher timeline lock poisoned")
            .iter()
            .map(|timeline| {
                (
                    timeline.semaphore,
                    timeline.last_submitted_frame.load(Ordering::Acquire),
                )
            })
            .collect();
        if targets.is_empty() {
            return;
        }

        let (semaphores, values): (Vec<_>, Vec<_>) = targets.into_iter().unzip();
        let wait_info = vk::SemaphoreWaitInfo::default().semaphores(&semaphores).values(&values);
        if let Err(e) = unsafe { self.handles.device.wait_semaphores(&wait_info, u64::MAX) } {
            warn!("Failed waiting for dispatcher timelines during teardown: {:?}", e);
        }
    }

    fn destroy_deferred(
        &self,
        entry: PendingDestruction,
    ) {
        let resources = || self.resources.write().expect("resource registry lock poisoned");
        unsafe {
            match entry.payload {
                DeferredResource::Buffer(metadata) => {
                    self.handles.device.destroy_buffer(metadata.buffer, None);
                    if let Err(e) = self
                        .allocator
                        .write()
                        .expect("allocator lock poisoned")
                        .free(metadata.allocation)
                    {
                        warn!(
                            "Failed to free allocation of buffer '{}': {:?}",
                            metadata._debug_name.as_deref().unwrap_or("<unnamed>"),
                            e
                        );
                    }
                    if let Some(key) = entry.key {
                        resources().buffers.remove(key);
                    }
                },
                DeferredResource::Texture(metadata) => {
                    if !metadata.swapchain_image {
                        self.handles.device.destroy_image_view(metadata.image_view, None);
                        self.handles.device.destroy_image(metadata.image, None);
                        if let Some(allocation) = metadata.allocation
                            && let Err(e) = self
                                .allocator
                                .write()
                                .expect("allocator lock poisoned")
                                .free(allocation)
                        {
                            warn!(
                                "Failed to free allocation of texture '{}': {:?}",
                                metadata._debug_name.as_deref().unwrap_or("<unnamed>"),
                                e
                            );
                        }
                    }
                    if let Some(key) = entry.key {
                        resources().textures.remove(key);
                    }
                },
                DeferredResource::Sampler(metadata) => {
                    self.handles.device.destroy_sampler(metadata.sampler, None);
                    if let Some(key) = entry.key {
                        resources().samplers.remove(key);
                    }
                },
                DeferredResource::Shader(metadata) => {
                    self.handles.device.destroy_pipeline(metadata.pipeline, None);
                    for module in metadata.shader_modules {
                        self.handles.device.destroy_shader_module(module, None);
                    }
                    if let Some(key) = entry.key {
                        resources().shaders.remove(key);
                    }
                },
                DeferredResource::Semaphore(metadata) => {
                    self.handles.device.destroy_semaphore(metadata.semaphore, None);
                    if let Some(key) = entry.key {
                        resources().semaphores.remove(key);
                    }
                },
                DeferredResource::SwapchainView(image_view) => {
                    self.handles.device.destroy_image_view(image_view, None);
                },
            }
        }
    }
}

impl Drop for DeviceContext {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping Vulkan device");
            if let Err(e) = self.handles.device.device_wait_idle() {
                warn!("Failed to wait for Vulkan device idle during drop: {:?}", e);
            }
            // Dispatchers hold an Arc to this context and unregister their
            // timelines on drop, so none can still be registered here.
            debug_assert!(
                self.dispatcher_timelines
                    .lock()
                    .expect("dispatcher timeline lock poisoned")
                    .is_empty(),
                "dispatcher timeline registered at device teardown"
            );
            self.collect_inner(true);

            // Get write access to resources so we can take ownership of allocations
            let mut resources = self.resources.write().unwrap();
            let mut allocator = self.allocator.write().unwrap();

            // Destroy shaders (no allocations to free)
            for shader_metadata in resources.shaders.values_mut().filter_map(Option::take) {
                for module in shader_metadata.shader_modules {
                    self.handles.device.destroy_shader_module(module, None);
                }
                self.handles.device.destroy_pipeline(shader_metadata.pipeline, None);
            }
            resources.shaders.clear();

            // Destroy buffers and free their allocations
            for buffer_metadata in resources.buffers.drain().filter_map(|(_, value)| value) {
                self.handles.device.destroy_buffer(buffer_metadata.buffer, None);
                if let Err(e) = allocator.free(buffer_metadata.allocation) {
                    warn!("Failed to free buffer allocation: {:?}", e);
                }
            }

            // Destroy textures and free their allocations
            for texture_metadata in resources.textures.drain().filter_map(|(_, value)| value) {
                if !texture_metadata.swapchain_image {
                    self.handles
                        .device
                        .destroy_image_view(texture_metadata.image_view, None);
                    self.handles.device.destroy_image(texture_metadata.image, None);
                    if let Some(allocation) = texture_metadata.allocation
                        && let Err(e) = allocator.free(allocation)
                    {
                        warn!("Failed to free texture allocation: {:?}", e);
                    }
                }
            }

            // Destroy semaphores (no allocations)
            for semaphore_metadata in resources.semaphores.values_mut().filter_map(Option::take) {
                self.handles
                    .device
                    .destroy_semaphore(semaphore_metadata.semaphore, None);
            }
            resources.semaphores.clear();

            // Destroy sampler objects (no allocations)
            for sampler_metadata in resources.samplers.drain().filter_map(|(_, value)| value) {
                self.handles.device.destroy_sampler(sampler_metadata.sampler, None);
            }

            // Drop resources and allocator locks before cleaning up descriptors
            drop(resources);
            drop(allocator);

            // Clean up bindless descriptor buffers and layouts
            // This must happen before destroy_device but after freeing resource allocations
            if let Ok(mut descriptors) = self.descriptors.write() {
                let allocator = self.allocator.clone();
                let _ = descriptors.samplers.destroy(&self.handles.device, allocator.clone());
                let _ = descriptors
                    .sampled_images
                    .destroy(&self.handles.device, allocator.clone());
                let _ = descriptors
                    .storage_images
                    .destroy(&self.handles.device, allocator.clone());
                if let Some(ref accel) = descriptors.acceleration_structures {
                    let _ = accel.destroy(&self.handles.device, allocator);
                }

                // Mark as cleaned up to prevent double-free in BindlessDescriptors::drop
                descriptors.cleaned_up = true;
            }

            // Now destroy pipeline layout and device
            self.handles
                .device
                .destroy_pipeline_layout(self.handles.pipeline_layout, None);
            self.handles.device.destroy_device(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vulkan::resource_manager::bindless_index;

    #[test]
    fn destroyed_resource_slot_is_not_reused_until_removed() {
        let mut resources = VulkanResources::default();
        let first = resources.samplers.insert(Some(SamplerMetadata {
            sampler: vk::Sampler::null(),
            _debug_name: None,
        }));

        let destroyed = resources.samplers.get_mut(first).and_then(Option::take);
        assert!(destroyed.is_some());
        assert!(resources.samplers.get(first).and_then(Option::as_ref).is_none());

        let second = resources.samplers.insert(Some(SamplerMetadata {
            sampler: vk::Sampler::null(),
            _debug_name: None,
        }));

        assert_ne!(bindless_index(first), bindless_index(second));

        resources.samplers.remove(first);
        let third = resources.samplers.insert(Some(SamplerMetadata {
            sampler: vk::Sampler::null(),
            _debug_name: None,
        }));

        assert_eq!(bindless_index(first), bindless_index(third));
    }

    /// Issue 05 acceptance criterion: destroying a buffer immediately after
    /// submitting work that uses it must be safe. The handle dies right away,
    /// the Vulkan object is parked in the deletion queue, and the queue
    /// drains once the dispatcher timeline passes the enqueue-time snapshot —
    /// including when the dispatcher submits nothing further after the
    /// destroy (the submitted-then-idle case).
    ///
    /// GPU-gated: requires a Vulkan device. Run with
    /// `cargo test -p monarch-gpu -- --ignored` (validation layers report
    /// any premature destruction).
    #[test]
    #[ignore = "requires a Vulkan device"]
    fn buffer_destroyed_after_submit_retires_without_wait_idle() {
        use crate::gpu::{CommandBuffer as _, Dispatcher as _, Instance as _, ResourceManager as _};
        use crate::types::{
            BufferCopyDesc, BufferCopyRegion, BufferDesc, BufferUsage, DeviceCreateDesc, DispatchCapabilities,
            DispatcherDesc, InstanceCreateDesc, SliceToBufferCopyDesc,
        };
        use crate::vulkan::VulkanApi;
        use std::time::{Duration, Instant};

        let instance = VulkanApi::initialize(InstanceCreateDesc {
            application_name: "destroy_after_submit_test",
            application_version: 1,
            enable_validation: true,
            ..Default::default()
        })
        .expect("Failed to initialize instance");

        let devices = instance.enumerate_devices(None).expect("Failed to enumerate devices");
        let selected = devices.first().expect("No suitable device");

        let device_resources = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Graphics.into(),
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                ..Default::default()
            })
            .expect("Failed to create device");
        let mut resource_manager = device_resources.resource_manager;
        let dispatcher = &device_resources.dispatchers[0];

        const SIZE: usize = 1024;
        let staging = resource_manager
            .create_buffer(&BufferDesc {
                debug_name: Some("destroy_after_submit staging"),
                size: SIZE,
                usage: BufferUsage::TransferSrc,
                location: crate::allocate::MemoryLocation::CpuToGpu,
                ..Default::default()
            })
            .expect("Failed to create staging buffer");
        let destination = resource_manager
            .create_buffer(&BufferDesc {
                debug_name: Some("destroy_after_submit destination"),
                size: SIZE,
                usage: BufferUsage::TransferDst | BufferUsage::Storage,
                location: crate::allocate::MemoryLocation::GpuOnly,
                ..Default::default()
            })
            .expect("Failed to create destination buffer");

        resource_manager
            .copy_slice_to_buffer(SliceToBufferCopyDesc {
                slice: &[7u8; SIZE],
                buffer: staging,
                offset: 0,
            })
            .expect("Failed to fill staging buffer");

        let mut command_buffer = dispatcher
            .begin_command_buffer()
            .expect("Failed to begin command buffer");
        command_buffer
            .copy_buffer(&BufferCopyDesc {
                src_buffer: staging,
                dst_buffer: destination,
                regions: &[BufferCopyRegion {
                    src_offset: 0,
                    dst_offset: 0,
                    size: SIZE as u64,
                }],
            })
            .expect("Failed to record copy");
        dispatcher
            .submit_command_buffer(command_buffer)
            .expect("Failed to submit");

        // Destroy while the copy may still be in flight: the handle must die
        // immediately, the Vulkan object must not.
        resource_manager.destroy_buffer(staging).expect("destroy_buffer failed");
        assert!(
            matches!(
                resource_manager.buffer_gpu_ptr(staging),
                Err(crate::types::ResourceError::InvalidHandle { .. })
            ),
            "destroyed handle still resolves"
        );

        let pending_len = || {
            resource_manager
                .device
                .pending_destruction
                .lock()
                .expect("pending destruction lock poisoned")
                .len()
        };
        assert!(pending_len() > 0, "destroy_buffer did not defer destruction");

        // No further submissions: retirement must happen anyway once the
        // already-submitted frame completes (collect runs on begin).
        let deadline = Instant::now() + Duration::from_secs(5);
        while pending_len() > 0 {
            assert!(
                Instant::now() < deadline,
                "deferred destruction did not retire after the submitted frame completed"
            );
            std::thread::sleep(Duration::from_millis(5));
            resource_manager.device.collect();
        }

        resource_manager
            .destroy_buffer(destination)
            .expect("Failed to destroy destination buffer");
        // Device teardown drains the queue; validation layers verify nothing
        // leaked and nothing was destroyed early.
    }
}

unsafe extern "system" fn vulkan_debug_callback(
    message_severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    message_type: vk::DebugUtilsMessageTypeFlagsEXT,
    p_callback_data: *const vk::DebugUtilsMessengerCallbackDataEXT,
    _user_data: *mut std::os::raw::c_void,
) -> vk::Bool32 {
    // SAFETY: p_callback_data is a valid pointer provided by the Vulkan runtime.
    // The string pointers within are either null (handled) or valid C strings.
    unsafe {
        let callback_data = *p_callback_data;
        let message_id_number: i32 = callback_data.message_id_number;

        let message_id_name = if callback_data.p_message_id_name.is_null() {
            Cow::from("")
        } else {
            CStr::from_ptr(callback_data.p_message_id_name).to_string_lossy()
        };

        let message = if callback_data.p_message.is_null() {
            Cow::from("")
        } else {
            CStr::from_ptr(callback_data.p_message).to_string_lossy()
        };

        match message_severity {
            vk::DebugUtilsMessageSeverityFlagsEXT::VERBOSE => {
                trace!(
                    "({:?} - {} [{}]): {}",
                    message_type,
                    message_id_name,
                    &message_id_number.to_string(),
                    message,
                );
            },
            vk::DebugUtilsMessageSeverityFlagsEXT::INFO => {
                debug!(
                    "({:?} - {} [{}]): {}",
                    message_type,
                    message_id_name,
                    &message_id_number.to_string(),
                    message,
                );
            },
            vk::DebugUtilsMessageSeverityFlagsEXT::WARNING => {
                warn!(
                    "({:?} - {} [{}]): {}",
                    message_type,
                    message_id_name,
                    &message_id_number.to_string(),
                    message,
                );
            },
            vk::DebugUtilsMessageSeverityFlagsEXT::ERROR => {
                error!(
                    "({:?} - {} [{}]): {}",
                    message_type,
                    message_id_name,
                    &message_id_number.to_string(),
                    message,
                );
            },
            _ => {
                debug!(
                    "[{:?}] ({:?} - {} [{}]): {}",
                    message_severity,
                    message_type,
                    message_id_name,
                    &message_id_number.to_string(),
                    message,
                );
            },
        }

        vk::FALSE
    } // unsafe
}
