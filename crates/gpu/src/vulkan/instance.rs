use ash::ext::debug_utils;
use ash::ext::descriptor_buffer;
use ash::ext::mesh_shader;
use ash::khr::{
    acceleration_structure, buffer_device_address, deferred_host_operations, dynamic_rendering, surface, swapchain,
    synchronization2, timeline_semaphore,
};
use ash::vk;

use log::{debug, error, trace, warn};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use slotmap::{DefaultKey, SlotMap};

use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::{
    borrow::Cow,
    error::Error,
    ffi::{CStr, CString},
    os::raw::c_char,
    sync::{Arc, RwLock, atomic},
};

use thiserror::Error;

use crate::{
    Api, DeviceResources, Instance,
    allocate::{Allocator, allocator::AllocatorCreateDesc},
    gpu::ResourceManager,
    temp_allocator,
    types::*,
};

use super::{
    //registry::{SyncRegistry, TextureSlot},
    VulkanApi,
    allocate::VulkanAllocator,
    command_buffer::{CommandBufferMutable, CommandBufferShared, VulkanCommandBuffer},
    descriptor_buffer::{BindlessDescriptors, DescriptorBufferProperties},
    dispatcher::{DispatcherShared, NUM_COMMAND_BUFFERS, VulkanDispatcher},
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
    pub(crate) debug_utils_loader: debug_utils::Instance,
    pub(crate) debug_callback: vk::DebugUtilsMessengerEXT,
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
    /// Per-set binding 0 offsets
    pub(crate) sampler_offset: u64,
    pub(crate) sampled_image_offset: u64,
    pub(crate) storage_image_offset: u64,
    pub(crate) accel_struct_offset: u64,
    pub(crate) properties: DescriptorBufferProperties,
}

/// Consolidated device-lifetime state. All device-related state lives here.
/// This replaces the previous DeviceShared struct with a cleaner separation
/// of hot-path (handles, descriptor_config) vs cold-path (resources, allocator) data.
pub(crate) struct DeviceContext {
    /// Immutable handles for hot path (no locks needed)
    pub(crate) handles: DeviceHandles,

    /// Immutable descriptor addresses (read without lock)
    pub(crate) descriptor_config: DescriptorConfig,

    /// Shared mutable state (requires locks)
    pub(crate) resources: RwLock<VulkanResources>,

    /// Allocator and descriptors - kept as Arc<RwLock<>> for now for incremental migration
    pub(crate) allocator: Arc<RwLock<Allocator<VulkanAllocator>>>,
    pub(crate) descriptors: Arc<RwLock<BindlessDescriptors>>,

    /// Runtime capabilities
    pub(crate) capabilities: DeviceCapabilities,

    /// For cleanup ordering - ensures instance outlives device
    #[allow(dead_code)]
    pub(crate) instance: Arc<InstanceShared>,
}

/// Type alias for backward compatibility during migration
pub(crate) type DeviceShared = DeviceContext;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct QueueDesc {
    capabilities: DispatchCapabilities,
    priority: Priority,
    queue_family: u32,
    queue_index: u32,
}

// Resource storage - bindless resources use registries, others use DashMaps
pub(crate) struct VulkanResources {
    pub(crate) buffers: SlotMap<DefaultKey, BufferMetadata>,
    pub(crate) textures: SlotMap<DefaultKey, TextureMetadata>,
    pub(crate) samplers: SlotMap<DefaultKey, SamplerMetadata>,
    pub(crate) shaders: SlotMap<DefaultKey, ShaderMetadata>,
    pub(crate) semaphores: SlotMap<DefaultKey, SemaphoreMetadata>,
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

#[derive(Error, Debug)]
pub enum DeviceCreationError {
    #[error("Required device extension '{extension}' is not supported by this physical device")]
    MissingExtension { extension: String },
    #[error("Multiple required device extensions are not supported: {extensions:?}")]
    MissingExtensions { extensions: Vec<String> },
    #[error("Required device feature '{feature}' is not supported by this physical device")]
    MissingFeature { feature: String },
    #[error("Multiple required device features are not supported: {features:?}")]
    MissingFeatures { features: Vec<String> },
    #[error("Vulkan device creation failed: {source}")]
    VulkanDeviceCreation { source: ash::vk::Result },
    #[error("Failed to enumerate device extensions: {source}")]
    ExtensionEnumeration { source: ash::vk::Result },
}

impl VulkanInstance {
    pub fn initialize(create_desc: InstanceCreateDesc) -> Result<Self, Box<dyn Error>> {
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

        let mut extension_names = create_desc.raw_display_handle.map_or(Vec::new(), |handle| {
            ash_window::enumerate_required_extensions(handle).unwrap().to_vec()
        });

        extension_names.push(debug_utils::NAME.as_ptr());
        //#[cfg(any(target_os = "macos", target_os = "ios"))]
        //{
        //    extension_names.push(KhrPortabilityEnumerationFn::name().as_ptr());
        //    // Enabling this extension is a requirement when using `VK_KHR_portability_subset`
        //    extension_names.push(KhrGetPhysicalDeviceProperties2Fn::name().as_ptr());
        //}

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

        let debug_utils_loader = debug_utils::Instance::new(&entry, &instance);
        let debug_callback = unsafe {
            debug_utils_loader
                .create_debug_utils_messenger(&debug_info, None)
                .unwrap()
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
            .push_next(&mut mesh_shader_features)
            .push_next(&mut buffer_device_address_features)
            .push_next(&mut dynamic_rendering_features)
            .push_next(&mut synchronization2_features);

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
    ) -> Result<VulkanSurface, Box<dyn Error>> {
        let surface = unsafe {
            ash_window::create_surface(
                &self.renderer.entry,
                &self.renderer.instance,
                window_handle
                    .display_handle()
                    .map_err(|e| format!("Failed to get display handle: {:?}", e))?
                    .as_raw(),
                window_handle
                    .window_handle()
                    .map_err(|e| format!("Failed to get window handle: {:?}", e))?
                    .as_raw(),
                None,
            )
            .unwrap()
        };

        Ok(VulkanSurface {
            shared: Arc::new(SurfaceShared {
                _renderer: Arc::clone(&self.renderer),
                surface_loader: surface::Instance::new(&self.renderer.entry, &self.renderer.instance),
                surface,
            }),
        })
    }

    fn enumerate_devices(
        &self,
        surface: Option<&VulkanSurface>,
    ) -> Result<Vec<DeviceDetails>, Box<dyn Error>> {
        let physical_devices = unsafe {
            self.renderer
                .instance
                .enumerate_physical_devices()
                .expect("Physical device error")
        };

        let details = physical_devices
            .iter()
            .map(|device| unsafe {
                let device_properties = self.renderer.instance.get_physical_device_properties(*device);

                let queue_families = self
                    .renderer
                    .instance
                    .get_physical_device_queue_family_properties(*device);

                // Check mesh shader support
                let mut mesh_shader_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
                let mut features2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut mesh_shader_features);

                self.renderer
                    .instance
                    .get_physical_device_features2(*device, &mut features2);

                let supports_mesh = mesh_shader_features.mesh_shader != 0;
                let surface_details = surface.map(|surface| {
                    let formats = surface
                        .shared
                        .surface_loader
                        .get_physical_device_surface_formats(*device, surface.shared.surface)
                        .unwrap();
                    let capabilities = surface
                        .shared
                        .surface_loader
                        .get_physical_device_surface_capabilities(*device, surface.shared.surface)
                        .unwrap();
                    let present_modes = surface
                        .shared
                        .surface_loader
                        .get_physical_device_surface_present_modes(*device, surface.shared.surface)
                        .unwrap();

                    let mut present_indices = Vec::new();
                    queue_families.iter().enumerate().for_each(|(idx, _queue)| {
                        let supports_surface = surface
                            .shared
                            .surface_loader
                            .get_physical_device_surface_support(*device, idx as u32, surface.shared.surface)
                            .unwrap();

                        if supports_surface {
                            present_indices.push(idx as u32);
                        }
                    });

                    SurfaceDetails {
                        present_indices,
                        supported_formats: formats.iter().map(|format| format.format.into()).collect(),
                        supported_usage: capabilities.supported_usage_flags.into(),
                        present_modes: present_modes.iter().map(|mode| (*mode).into()).collect(),
                        min_image_count: capabilities.min_image_count,
                        max_image_count: capabilities.max_image_count,
                        min_extent: capabilities.min_image_extent.into(),
                        max_extent: capabilities.max_image_extent.into(),
                        current_extent: capabilities.current_extent.into(),
                    }
                });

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
                    .map(|(idx, qf)| {
                        let mut caps = DispatchCapabilities::None;
                        if qf.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
                            caps |= DispatchCapabilities::Graphics;
                        }
                        if qf.queue_flags.contains(vk::QueueFlags::COMPUTE) {
                            caps |= DispatchCapabilities::Compute;
                        }
                        if qf.queue_flags.contains(vk::QueueFlags::TRANSFER) {
                            caps |= DispatchCapabilities::Transfer;
                        }
                        QueueFamilyInfo {
                            capabilities: caps,
                            queue_count: qf.queue_count,
                            supports_present: surface_details
                                .as_ref()
                                .map(|sd| sd.present_indices.contains(&(idx as u32)))
                                .unwrap_or(false),
                        }
                    })
                    .collect();

                DeviceDetails {
                    device_name,
                    device_type: device_properties.device_type.into(),
                    device_id: device_properties.device_id,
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
                }
            })
            .collect();

        Ok(details)
    }

    fn create_device(
        &self,
        create_desc: DeviceCreateDesc,
    ) -> Result<DeviceResources<Self::A>, Box<dyn Error>> {
        let DeviceCreateDesc {
            device_id,
            dispatcher_descs,
            extensions,
        } = create_desc;

        let physical_devices = unsafe {
            self.renderer
                .instance
                .enumerate_physical_devices()
                .expect("Physical device error")
        };

        let physical_device = physical_devices
            .iter()
            .find(|device| unsafe {
                let properties = self.renderer.instance.get_physical_device_properties(**device);
                properties.device_id == device_id
            })
            .unwrap_or_else(|| panic!("Could not find device with id {device_id}"));

        let mut queue_slots = Vec::<QueueDesc>::new();
        let mut queue_families = 0;

        unsafe {
            self.renderer
                .instance
                .get_physical_device_queue_family_properties(*physical_device)
                .iter()
                .enumerate()
                .for_each(|(index, info)| {
                    queue_families = index + 1;
                    (0..info.queue_count).for_each(|idx| {
                        let mut capabilities: DispatchCapabilities = info.queue_flags.into();
                        if capabilities.contains(DispatchCapabilities::Graphics) {
                            capabilities = capabilities.union(DispatchCapabilities::Present)
                        }

                        queue_slots.push(QueueDesc {
                            capabilities,
                            priority: Priority::High,
                            queue_family: index as u32,
                            queue_index: idx,
                        });
                    });
                });
        }

        // More specific queue slots are sorted earlier in the array
        // to ensure they are filled before more general ones.
        queue_slots.sort();

        let queue_descs = dispatcher_descs
            .iter()
            .map(|DispatcherDesc { capabilities, priority }| {
                QueueDesc {
                    capabilities: *capabilities,
                    priority: *priority,
                    queue_family: 0, // Ignored
                    queue_index: 0,  // Ignored
                }
            })
            .collect::<Vec<_>>();

        let mut slot_uses = queue_slots.iter().map(|_| 0).collect::<Vec<_>>();
        let dispatch_queues = queue_descs
            .iter()
            .map(|desc| {
                let mut candidate_idx = None;
                for (idx, slot) in queue_slots.iter_mut().enumerate() {
                    if !slot.capabilities.contains(desc.capabilities) {
                        continue;
                    }

                    if candidate_idx.is_none() {
                        candidate_idx = Some(idx);
                    } else if slot_uses[idx] < slot_uses[candidate_idx.unwrap()] {
                        candidate_idx = Some(idx);
                        break;
                    }
                }

                if let Some(idx) = candidate_idx {
                    slot_uses[idx] += 1;
                    Ok(QueueDesc {
                        capabilities: desc.capabilities,
                        priority: desc.priority,
                        queue_family: queue_slots[idx].queue_family,
                        queue_index: queue_slots[idx].queue_index,
                    })
                } else {
                    Err("Unable to find suitable queue for dispatcher".into())
                }
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        // (Queue Family, Vec<(Queue Index, Queue Priority)>)
        let mut queue_priorities = (0..queue_families)
            .map(|_| Vec::<(u32, f32)>::new())
            .collect::<Vec<_>>();

        dispatch_queues.iter().for_each(|queue| {
            let priorities = &mut queue_priorities[queue.queue_family as usize];
            let priority = queue.priority.value();
            let existing = priorities.iter_mut().find(|(idx, _)| *idx == queue.queue_index);

            if let Some(idx_pri) = existing {
                idx_pri.1 = idx_pri.1.max(priority);
            } else {
                priorities.push((queue.queue_index, priority));
            }
        });

        let just_priorities = queue_priorities
            .iter()
            .map(|idx_priorities| idx_priorities.iter().map(|(_, priority)| *priority).collect::<Vec<_>>())
            .collect::<Vec<_>>();

        let queue_create_infos = just_priorities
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

        Self::validate_device_extensions(&self.renderer.instance, *physical_device, &required_extensions)
            .map_err(|e| Box::new(e) as Box<dyn Error>)?;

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
                    return Err(Box::new(DeviceCreationError::MissingExtension {
                        extension: mesh_shader_name,
                    }));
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
            .push_next(&mut descriptor_buffer_feature)
            .push_next(&mut vulkan_11_features)
            .push_next(&mut vulkan_12_features)
            .push_next(&mut vulkan_13_features);

        // Only add mesh shader features if the extension is enabled
        if enable_mesh_shaders {
            device_create_info = device_create_info.push_next(&mut mesh_shader_features);
        }

        // Only add acceleration structure features if the extension is enabled
        if enable_acceleration_structures {
            device_create_info = device_create_info.push_next(&mut acceleration_structure_feature);
        }

        let device = unsafe {
            self.renderer
                .instance
                .create_device(*physical_device, &device_create_info, None)
                .map_err(|source| DeviceCreationError::VulkanDeviceCreation { source })
                .map_err(|e| Box::new(e) as Box<dyn Error>)?
        };

        let _memory_properties = unsafe {
            self.renderer
                .instance
                .get_physical_device_memory_properties(*physical_device)
        };

        // Load mesh shader extension only if it was enabled
        let mesh_shader_ext = if enable_mesh_shaders {
            Some(mesh_shader::Device::new(&self.renderer.instance, &device))
        } else {
            None
        };

        // Load descriptor buffer extension and query properties
        let descriptor_buffer_ext = descriptor_buffer::Device::new(&self.renderer.instance, &device);
        let descriptor_buffer_props = DescriptorBufferProperties::build(
            &self.renderer.instance,
            &device,
            *physical_device,
            enable_acceleration_structures,
        )?;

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
        let descriptors = Arc::new(RwLock::new(BindlessDescriptors::new_from_handles(
            &handles,
            &allocator,
            descriptor_buffer_props.clone(),
        )?));

        // Extract immutable descriptor config from the created descriptors
        let descriptor_config = {
            let desc = descriptors
                .read()
                .map_err(|_| "Failed to lock descriptors for reading")?;
            DescriptorConfig {
                samplers_address: desc.samplers.device_address,
                sampled_images_address: desc.sampled_images.device_address,
                storage_images_address: desc.storage_images.device_address,
                accel_structs_address: desc.acceleration_structures.as_ref().map(|a| a.device_address),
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
            allocator: allocator.clone(),
            descriptors: descriptors.clone(),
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
            debug_name: Some("Default Index Buffer".into()),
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

        let device = &device_shared.handles.device;
        let dispatchers = dispatch_queues
            .iter()
            .map(|slot| {
                let queue = unsafe { device.get_device_queue(slot.queue_family as _, slot.queue_index as _) };
                let command_buffers = std::array::from_fn(|buffer_idx| {
                    let pool_create_info = vk::CommandPoolCreateInfo::default()
                        .queue_family_index(slot.queue_family as _)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);

                    let command_pool = unsafe { device.create_command_pool(&pool_create_info, None)? };

                    let buffer_create_info = vk::CommandBufferAllocateInfo::default()
                        .command_pool(command_pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1);

                    let command_buffer = unsafe { device.allocate_command_buffers(&buffer_create_info)?[0] };

                    let image_acquired = unsafe { device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)? };

                    let temp_allocator = RwLock::new(temp_allocator::TempAllocator::new(
                        16 * 1024 * 1024, // 16MB blocks
                        device_shared.clone(),
                        allocator.clone(),
                    )?);

                    Ok(Mutex::new(Some(VulkanCommandBuffer {
                        shared: Arc::new(CommandBufferShared {
                            device: device_shared.clone(),
                            buffer_index: buffer_idx,
                            family_index: slot.queue_family,
                            command_pool,
                            command_buffer,
                            temp_allocator,
                            default_index_buffer,
                            image_acquired,
                            mutable_state: RwLock::new(CommandBufferMutable {
                                frame_number: 0,
                                signal_semaphores: Vec::new(),
                                wait_semaphores: Vec::new(),
                                swapchain_opt: None,
                            }),
                        }),
                    })))
                }) as [Result<_, Box<dyn Error>>; NUM_COMMAND_BUFFERS];

                if command_buffers.iter().any(|res| res.is_err()) {
                    return Err(command_buffers.into_iter().find_map(|res| res.err()).unwrap());
                }

                let timeline = {
                    let mut type_info = vk::SemaphoreTypeCreateInfo::default()
                        .semaphore_type(vk::SemaphoreType::TIMELINE)
                        .initial_value(0);

                    let create_info = vk::SemaphoreCreateInfo::default().push_next(&mut type_info);
                    unsafe { device.create_semaphore(&create_info, None)? }
                };

                Ok(VulkanDispatcher {
                    shared: Arc::new(DispatcherShared {
                        device: device_shared.clone(),
                        frame_number: AtomicU64::new(1),
                        timeline,
                        _capabilities: slot.capabilities,
                        _priority: slot.priority,
                        queue,
                        family_index: slot.queue_family,
                        _queue_index: slot.queue_index,
                        command_buffers: command_buffers.map(|res| res.unwrap()),
                    }),
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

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
    ) -> Result<<Self::A as Api>::Swapchain, Box<dyn Error>> {
        let resource_manager = create_desc.resource_manager;
        let surface = create_desc.surface;
        let old_swapchain = create_desc.old_swapchain;

        let surface_formats = unsafe {
            surface.shared.surface_loader.get_physical_device_surface_formats(
                resource_manager.device.handles.physical_device,
                surface.shared.surface,
            )?
        };

        let surface_capabilities = unsafe {
            surface.shared.surface_loader.get_physical_device_surface_capabilities(
                resource_manager.device.handles.physical_device,
                surface.shared.surface,
            )?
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

        let swapchain_loader = swapchain::Device::new(&self.renderer.instance, &resource_manager.device.handles.device);
        let swapchain_builder = vk::SwapchainCreateInfoKHR::default()
            .surface(surface.shared.surface)
            .min_image_count(image_count)
            .image_color_space(selected_format.color_space)
            .image_format(create_desc.format.into())
            .image_extent(create_desc.extent.into())
            .image_usage(create_desc.usage.into())
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(vk::SurfaceTransformFlagsKHR::IDENTITY)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(create_desc.present_mode.into())
            .clipped(true)
            .image_array_layers(1);

        let swapchain_create_info = if let Some(old_swapchain) = old_swapchain {
            unsafe {
                for image in old_swapchain.shared.images.write().unwrap().iter() {
                    resource_manager
                        .device
                        .handles
                        .device
                        .destroy_image_view(image.image_view, None);
                }
            }

            old_swapchain.shared.recreated.store(true, atomic::Ordering::Relaxed);
            swapchain_builder.old_swapchain(old_swapchain.shared.swapchain)
        } else {
            swapchain_builder
        };

        let swapchain = unsafe { swapchain_loader.create_swapchain(&swapchain_create_info, None).unwrap() };

        let present_images = unsafe { swapchain_loader.get_swapchain_images(swapchain).unwrap() };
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
                    .map_err(|_| "Failed to lock resource registry for writing")?;

                let key = resources.textures.insert(TextureMetadata {
                    image: *image,
                    image_view,
                    allocation: None, // Swapchain images don't have separate allocations
                    format: create_desc.format.into(),
                    aspect_mask: create_desc.format.aspects().into(),
                    _debug_name: Some(format!("swapchain_image_{}", idx)),
                    swapchain_image: true,
                });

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
                    image_extent: create_desc.extent.into(),
                    image_index: idx as _,
                    image_rendered,
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        Ok(VulkanSwapchain {
            shared: Arc::new(SwapchainShared {
                swapchain,
                swapchain_loader,
                device: resource_manager.device.clone(),
                _surface: surface.shared.clone(),
                image_format: create_desc.format.into(),
                image_usage: create_desc.usage.into(),
                _image_extent: create_desc.extent.into(),
                images: RwLock::new(swapchain_images),
                recreated: atomic::AtomicBool::new(false),
            }),
        })
    }

    fn query_surface_details(
        &self,
        device_id: DeviceId,
        surface: &VulkanSurface,
    ) -> Result<SurfaceDetails, Box<dyn Error>> {
        let physical_devices = unsafe {
            self.renderer
                .instance
                .enumerate_physical_devices()
                .expect("Physical device error")
        };

        let physical_device = physical_devices
            .iter()
            .find(|device| unsafe {
                let properties = self.renderer.instance.get_physical_device_properties(**device);
                properties.device_id == device_id
            })
            .unwrap_or_else(|| panic!("Could not find device with id {device_id}"));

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
            self.debug_utils_loader
                .destroy_debug_utils_messenger(self.debug_callback, None);
            self.instance.destroy_instance(None);
        }
    }
}

impl Drop for DeviceContext {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping Vulkan device");
            self.handles.device.device_wait_idle().unwrap();

            // Get write access to resources so we can take ownership of allocations
            let mut resources = self.resources.write().unwrap();
            let mut allocator = self.allocator.write().unwrap();

            // Destroy shaders (no allocations to free)
            for shader_metadata in resources.shaders.values() {
                for module in &shader_metadata.shader_modules {
                    self.handles.device.destroy_shader_module(*module, None);
                }
                self.handles.device.destroy_pipeline(shader_metadata.pipeline, None);
            }
            resources.shaders.clear();

            // Destroy buffers and free their allocations
            for (_, buffer_metadata) in resources.buffers.drain() {
                self.handles.device.destroy_buffer(buffer_metadata.buffer, None);
                if let Err(e) = allocator.free(buffer_metadata.allocation) {
                    warn!("Failed to free buffer allocation: {:?}", e);
                }
            }

            // Destroy textures and free their allocations
            for (_, texture_metadata) in resources.textures.drain() {
                if !texture_metadata.swapchain_image {
                    self.handles
                        .device
                        .destroy_image_view(texture_metadata.image_view, None);
                    self.handles.device.destroy_image(texture_metadata.image, None);
                    if let Some(allocation) = texture_metadata.allocation {
                        if let Err(e) = allocator.free(allocation) {
                            warn!("Failed to free texture allocation: {:?}", e);
                        }
                    }
                }
            }

            // Destroy semaphores (no allocations)
            for semaphore_metadata in resources.semaphores.values() {
                self.handles
                    .device
                    .destroy_semaphore(semaphore_metadata.semaphore, None);
            }
            resources.semaphores.clear();

            // Destroy sampler objects (no allocations)
            for (_, sampler_metadata) in resources.samplers.drain() {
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
