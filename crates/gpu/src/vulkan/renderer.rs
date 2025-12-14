use ash::ext::debug_utils;
use ash::ext::descriptor_buffer;
use ash::ext::mesh_shader;
use ash::khr::{buffer_device_address, dynamic_rendering, surface, swapchain, synchronization2};
use ash::vk::{self, Handle as VkHandle};

use log::debug;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use dashmap::DashMap;

use std::{
    borrow::Cow,
    collections::VecDeque,
    error::Error,
    ffi::{CStr, CString},
    os::raw::c_char,
    sync::{Arc, RwLock, atomic},
};

use thiserror::Error;

use crate::{
    Api, DeviceResources, Renderer,
    allocate::{Allocator, allocator::AllocatorCreateDesc},
    types::*,
};

use super::{
    metadata::*,
    registry::{SyncRegistry, TextureSlot},
    VulkanApi,
    allocate::VulkanAllocator,
    dispatcher::{DispatcherShared, SyncObjects, VulkanDispatchSpan, VulkanDispatcher},
    resource_manager::VulkanResourceManager,
    surface::{SurfaceShared, VulkanSurface},
    swapchain::{SwapchainImage, SwapchainShared, VulkanSwapchain},
};

pub struct VulkanRenderer {
    pub(crate) renderer: Arc<RendererShared>,
}

pub(crate) struct RendererShared {
    pub(crate) entry: ash::Entry,
    pub(crate) instance: ash::Instance,
    pub(crate) debug_utils_loader: debug_utils::Instance,
    pub(crate) debug_callback: vk::DebugUtilsMessengerEXT,
}

pub(crate) struct DeviceShared {
    pub(crate) renderer: Arc<RendererShared>,
    pub(crate) device: ash::Device,
    pub(crate) physical_device: vk::PhysicalDevice,
    pub(crate) _memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub(crate) resources: VulkanResources,
    pub(crate) mesh_shader_ext: Option<mesh_shader::Device>,
    pub(crate) descriptor_buffer_ext: descriptor_buffer::Device,
    pub(crate) descriptor_buffer_props: DescriptorBufferProperties,
    pub(crate) capabilities: DeviceCapabilities,
}

/// Properties queried from VK_EXT_descriptor_buffer for descriptor sizing
#[derive(Debug, Clone, Copy)]
pub(crate) struct DescriptorBufferProperties {
    /// Size of a combined image sampler descriptor in bytes
    pub(crate) combined_image_sampler_descriptor_size: usize,
    /// Size of a sampled image descriptor in bytes
    pub(crate) sampled_image_descriptor_size: usize,
    /// Size of a storage image descriptor in bytes
    pub(crate) storage_image_descriptor_size: usize,
    /// Size of a uniform buffer descriptor in bytes
    pub(crate) uniform_buffer_descriptor_size: usize,
    /// Size of a storage buffer descriptor in bytes
    pub(crate) storage_buffer_descriptor_size: usize,
    /// Size of a sampler descriptor in bytes
    pub(crate) sampler_descriptor_size: usize,
    /// Required alignment for descriptor buffer offsets
    pub(crate) descriptor_buffer_offset_alignment: vk::DeviceSize,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct QueueDesc {
    capabilities: DispatchCapabilities,
    priority: Priority,
    queue_family: u32,
    queue_index: u32,
}

// Resource storage - bindless resources use registries, others use DashMaps
pub(crate) struct VulkanResources {
    // Bindless resources use generational registries
    pub(crate) buffers: SyncRegistry<Buffer>,
    pub(crate) textures: SyncRegistry<Texture>,

    // Non-bindless resources keep DashMap-based metadata storage
    pub(crate) shaders: DashMap<u64, ShaderMetadata>,
    pub(crate) bind_group_layouts: DashMap<u64, BindGroupLayoutMetadata>,
    pub(crate) bind_groups: DashMap<u64, BindGroupMetadata>,
    pub(crate) semaphores: DashMap<u64, SemaphoreMetadata>,
}

impl Default for VulkanResources {
    fn default() -> Self {
        Self {
            buffers: SyncRegistry::<Buffer>::new(1024),
            textures: SyncRegistry::<Texture>::new(1024),
            shaders: DashMap::new(),
            bind_group_layouts: DashMap::new(),
            bind_groups: DashMap::new(),
            semaphores: DashMap::new(),
        }
    }
}


// AIDEV-NOTE: Custom error types for better device creation error reporting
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

impl VulkanRenderer {
    pub fn initialize(create_desc: RendererCreateDesc) -> Result<Self, Box<dyn Error>> {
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

        Ok(VulkanRenderer {
            renderer: Arc::new(RendererShared {
                entry,
                instance,
                debug_utils_loader,
                debug_callback,
            }),
        })
    }

    // AIDEV-NOTE: Validates that all required device extensions are supported by the physical device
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

    // AIDEV-NOTE: Validates that all required device features are supported by the physical device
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

impl Renderer for VulkanRenderer {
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
                let mut features2 = vk::PhysicalDeviceFeatures2::default()
                    .push_next(&mut mesh_shader_features);
                self.renderer.instance.get_physical_device_features2(*device, &mut features2);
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
                    let mut usages = Vec::new();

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

                    [
                        (vk::ImageUsageFlags::COLOR_ATTACHMENT, ImageUsage::Color),
                        (vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, ImageUsage::DepthStencil),
                        (vk::ImageUsageFlags::SAMPLED, ImageUsage::Sampled),
                        (vk::ImageUsageFlags::STORAGE, ImageUsage::Storage),
                        (vk::ImageUsageFlags::TRANSFER_SRC, ImageUsage::TransferSrc),
                        (vk::ImageUsageFlags::TRANSFER_DST, ImageUsage::TransferDst),
                        (vk::ImageUsageFlags::TRANSIENT_ATTACHMENT, ImageUsage::Transient),
                        (vk::ImageUsageFlags::INPUT_ATTACHMENT, ImageUsage::Input),
                    ]
                    .iter()
                    .for_each(|(flag, usage)| {
                        if capabilities.supported_usage_flags.contains(*flag) {
                            usages.push(*usage);
                        }
                    });

                    SurfaceDetails {
                        present_indices,
                        supported_formats: formats.iter().map(|format| format.format.into()).collect(),
                        supported_usages: usages,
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
                }
            })
            .collect();

        Ok(details)
    }


    fn create_device(
        &self,
        create_desc: DeviceCreateDesc,
    ) -> Result<DeviceResources<Self::A>, Box<dyn Error>> {
        let DeviceCreateDesc { device_id, dispatcher_descs, extensions } = create_desc;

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
        ];

        // AIDEV-NOTE: First validate required extensions - these must be available
        Self::validate_device_extensions(&self.renderer.instance, *physical_device, &required_extensions)
            .map_err(|e| Box::new(e) as Box<dyn Error>)?;

        // Check availability of optional extensions and update flags accordingly
        let available_extensions = unsafe {
            self.renderer.instance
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

        // Build final extension list
        let mut device_extension_names_raw = required_extensions;
        if enable_mesh_shaders {
            device_extension_names_raw.push(mesh_shader::NAME.as_ptr());
        }

        let features = vk::PhysicalDeviceFeatures::default()
            .shader_clip_distance(true)
            .sampler_anisotropy(true);

        let mut buffer_device_address_feature =
            vk::PhysicalDeviceBufferDeviceAddressFeatures::default().buffer_device_address(true);

        let mut dynamic_rendering_feature =
            vk::PhysicalDeviceDynamicRenderingFeatures::default().dynamic_rendering(true);

        let mut synchronization2_feature = vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true);

        let mut mesh_shader_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default()
            .mesh_shader(true)
            .task_shader(true);

        // Descriptor buffer features
        let mut descriptor_buffer_features = vk::PhysicalDeviceDescriptorBufferFeaturesEXT::default()
            .descriptor_buffer(true);

        // Skip feature validation for now since we handle optional features at extension level
        // TODO: Could add granular feature validation here in the future if needed

        // Build device create info with conditional feature chaining
        let mut device_create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_create_infos)
            .enabled_extension_names(&device_extension_names_raw)
            .enabled_features(&features)
            .push_next(&mut dynamic_rendering_feature)
            .push_next(&mut synchronization2_feature)
            .push_next(&mut buffer_device_address_feature)
            .push_next(&mut descriptor_buffer_features);

        // Only add mesh shader features if the extension is enabled
        if enable_mesh_shaders {
            device_create_info = device_create_info.push_next(&mut mesh_shader_features);
        }

        let device = unsafe {
            self.renderer
                .instance
                .create_device(*physical_device, &device_create_info, None)
                .map_err(|source| DeviceCreationError::VulkanDeviceCreation { source })
                .map_err(|e| Box::new(e) as Box<dyn Error>)?
        };

        let memory_properties = unsafe {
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
        let descriptor_buffer_props = {
            let mut props = vk::PhysicalDeviceDescriptorBufferPropertiesEXT::default();
            let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut props);
            unsafe {
                self.renderer.instance.get_physical_device_properties2(*physical_device, &mut props2);
            }
            DescriptorBufferProperties {
                combined_image_sampler_descriptor_size: props.combined_image_sampler_descriptor_size,
                sampled_image_descriptor_size: props.sampled_image_descriptor_size,
                storage_image_descriptor_size: props.storage_image_descriptor_size,
                uniform_buffer_descriptor_size: props.uniform_buffer_descriptor_size,
                storage_buffer_descriptor_size: props.storage_buffer_descriptor_size,
                sampler_descriptor_size: props.sampler_descriptor_size,
                descriptor_buffer_offset_alignment: props.descriptor_buffer_offset_alignment,
            }
        };

        debug!("Descriptor buffer properties: {:?}", descriptor_buffer_props);

        let device_shared = Arc::new(DeviceShared {
            device,
            _memory_properties: memory_properties,
            renderer: self.renderer.clone(),
            physical_device: *physical_device,
            resources: VulkanResources::default(),
            mesh_shader_ext,
            descriptor_buffer_ext,
            descriptor_buffer_props,
            capabilities: DeviceCapabilities {
                mesh_shaders: enable_mesh_shaders,
            },
        });

        let allocator = Arc::new(RwLock::new(Allocator::new(AllocatorCreateDesc {
            device: VulkanAllocator::new(device_shared.clone(), device_shared.physical_device),
            buffer_device_address: true,
            allocation_sizes: Default::default(),
        })));

        let device = &device_shared.device;

        let dispatchers = dispatch_queues
            .iter()
            .map(|slot| {
                let queue = unsafe { device.get_device_queue(slot.queue_family as _, slot.queue_index as _) };

                let frames = (0..4)
                    .map(|_| {
                        let command_pool = unsafe {
                            device
                                .create_command_pool(
                                    &vk::CommandPoolCreateInfo::default()
                                        .queue_family_index(slot.queue_family as _)
                                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                                    None,
                                )
                                .unwrap()
                        };

                        let command_buffer = unsafe {
                            device
                                .allocate_command_buffers(
                                    &vk::CommandBufferAllocateInfo::default()
                                        .command_pool(command_pool)
                                        .level(vk::CommandBufferLevel::PRIMARY)
                                        .command_buffer_count(1),
                                )
                                .unwrap()[0]
                        };

                        let (image_acquired, render_finished, in_flight_fence) = unsafe {
                            (
                                device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                                device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                                device.create_fence(
                                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                                    None,
                                )?,
                            )
                        };

                        let image_acquired_handle = Handle::new(VkHandle::as_raw(image_acquired));
                        let render_finished_handle = Handle::new(VkHandle::as_raw(render_finished));

                        // Store metadata for semaphores
                        device_shared.resources.semaphores.insert(
                            image_acquired_handle.data(),
                            SemaphoreMetadata {
                                _debug_name: Some("image_acquired".to_string()),
                            }
                        );
                        device_shared.resources.semaphores.insert(
                            render_finished_handle.data(),
                            SemaphoreMetadata {
                                _debug_name: Some("render_finished".to_string()),
                            }
                        );

                        Ok(VulkanDispatchSpan {
                            command_pool,
                            command_buffer,
                            sync_objects: SyncObjects {
                                image_acquired: image_acquired_handle,
                                render_finished: render_finished_handle,
                                in_flight_fence,
                            },
                        })
                    })
                    .collect::<Result<VecDeque<_>, Box<dyn Error>>>()?;

                #[allow(clippy::arc_with_non_send_sync)]
                Ok(VulkanDispatcher {
                    shared: Arc::new(DispatcherShared {
                        device: device_shared.clone(),
                        allocator: allocator.clone(),
                        _capabilities: slot.capabilities,
                        _priority: slot.priority,
                        queue,
                        family_index: slot.queue_family,
                        _queue_index: slot.queue_index,
                        temp_allocator_pool: RwLock::new(Vec::new()),
                        temp_allocator_block_size: 16 * 1024 * 1024, // 16MB blocks
                        spans: RwLock::new(frames),
                    }),
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        Ok(DeviceResources {
            resource_manager: VulkanResourceManager {
                device: device_shared.clone(),
                allocator: allocator.clone(),
            },
            dispatchers,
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
            surface
                .shared
                .surface_loader
                .get_physical_device_surface_formats(resource_manager.device.physical_device, surface.shared.surface)?
        };

        let surface_capabilities = unsafe {
            surface
                .shared
                .surface_loader
                .get_physical_device_surface_capabilities(resource_manager.device.physical_device, surface.shared.surface)?
        };

        let selected_format = surface_formats
            .iter()
            .find(|format| format.format == create_desc.format.into())
            .expect("Could not find suitable surface format");

        // Clamp image count to surface limits
        let image_count = create_desc.image_count
            .max(surface_capabilities.min_image_count)
            .min(if surface_capabilities.max_image_count == 0 {
                u32::MAX
            } else {
                surface_capabilities.max_image_count
            });

        let swapchain_loader = swapchain::Device::new(&self.renderer.instance, &resource_manager.device.device);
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
                        .device
                        .create_image_view(&create_view_info, None)
                        .unwrap()
                };

                // Allocate handle in registry for swapchain image
                let image_handle = resource_manager.device.resources.textures.allocate(TextureSlot {
                    image: *image,
                    image_view,
                    sampler: None,
                    allocation: None, // Swapchain images don't have separate allocations
                    format: create_desc.format.into(),
                    debug_name: Some(format!("swapchain_image_{}", idx)),
                    swapchain_image: true,
                });

                SwapchainImage {
                    image: *image,
                    image_handle,
                    image_view,
                    image_extent: create_desc.extent.into(),
                    image_index: idx as _,
                }
            })
            .collect();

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
}

impl Drop for RendererShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan renderer");
        unsafe {
            self.debug_utils_loader
                .destroy_debug_utils_messenger(self.debug_callback, None);
            self.instance.destroy_instance(None);
        }
    }
}

impl Drop for DeviceShared {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping Vulkan device");
            self.device.device_wait_idle().unwrap();

            // Iterate through DashMaps instead of SlotMaps
            self.resources.shaders.iter().for_each(|entry| {
                let (handle_raw, metadata) = entry.pair();
                metadata.shader_modules.iter().for_each(|module| {
                    self.device.destroy_shader_module(*module, None);
                });
                // Use stored pipeline_layout and reconstruct pipeline from handle
                use ash::vk::Handle as VkHandle;
                let pipeline = vk::Pipeline::from_raw(*handle_raw);
                self.device.destroy_pipeline_layout(metadata.pipeline_layout, None);
                self.device.destroy_pipeline(pipeline, None);
            });

            // Cleanup buffers from registry
            self.resources.buffers.iter_with(|registry| {
                for (_handle, slot) in registry.iter() {
                    self.device.destroy_buffer(slot.buffer, None);
                    // Allocation will be freed when slot is dropped
                }
            });

            // Cleanup textures from registry
            self.resources.textures.iter_with(|registry| {
                for (_handle, slot) in registry.iter() {
                    if !slot.swapchain_image {
                        self.device.destroy_image_view(slot.image_view, None);
                        if let Some(sampler) = slot.sampler {
                            self.device.destroy_sampler(sampler, None);
                        }
                        self.device.destroy_image(slot.image, None);
                    }
                }
            });

            self.resources.bind_group_layouts.iter().for_each(|entry| {
                let (handle_raw, _metadata) = entry.pair();
                use ash::vk::Handle as VkHandle;
                self.device.destroy_descriptor_set_layout(vk::DescriptorSetLayout::from_raw(*handle_raw), None);
            });

            self.resources.bind_groups.iter().for_each(|entry| {
                let (_handle_raw, metadata) = entry.pair();
                // Use stored descriptor_pool handle for proper destruction
                self.device.destroy_descriptor_pool(metadata.descriptor_pool, None);
            });

            self.resources.semaphores.iter().for_each(|entry| {
                let (handle_raw, _metadata) = entry.pair();
                use ash::vk::Handle as VkHandle;
                self.device.destroy_semaphore(vk::Semaphore::from_raw(*handle_raw), None);
            });

            self.device.destroy_device(None);
        }
    }
}

unsafe extern "system" fn vulkan_debug_callback(
    message_severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    message_type: vk::DebugUtilsMessageTypeFlagsEXT,
    p_callback_data: *const vk::DebugUtilsMessengerCallbackDataEXT,
    _user_data: *mut std::os::raw::c_void,
) -> vk::Bool32 {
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

    debug!(
        "[{:?}] ({:?} - {} [{}]): {}",
        message_severity,
        message_type,
        message_id_name,
        &message_id_number.to_string(),
        message,
    );

    vk::FALSE
}
