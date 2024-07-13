use ash::vk;
use ash::extensions::{
    ext::DebugUtils,
    khr::{ DynamicRendering, Surface, Swapchain, Synchronization2 },
};

use raw_window_handle::{
    HasRawDisplayHandle,
    HasRawWindowHandle,
};

use std::{
    borrow::Cow,
    error::Error,
    ffi::{ CStr, CString },
    os::raw::c_char,
    sync::{ Arc, RwLock },
};

use crate::{
    allocate::allocator::{ AllocatorCreateDesc, Allocator },
    temp_allocator::TempAllocator,
    types::*,
    MonarchRenderer,
};

use super::{
    allocate::VulkanAllocator,
    device::{ DeviceResources, VulkanDevice },
    dispatcher::{ SyncObjects, VulkanDispatcher, VulkanDispatchFrame },
    swapchain::{ SwapchainImage, SwapchainInfo, VulkanSwapchain },
    surface::VulkanSurface,
    types::VkTexture,
};

pub struct VulkanRenderer {
    pub entry:    ash::Entry,
    pub instance: ash::Instance,

    pub debug_utils_loader: DebugUtils,
    pub debug_callback:     vk::DebugUtilsMessengerEXT,
}

pub struct Texture {
    pub texture_image:        vk::Image,
    pub texture_image_memory: vk::DeviceMemory,
    pub texture_image_view:   vk::ImageView,
}

impl MonarchRenderer for VulkanRenderer {
    type Device    = VulkanDevice;
    type Surface   = VulkanSurface;
    type Swapchain = VulkanSwapchain;

    #[allow(refining_impl_trait)]
    fn initialize(
        create_desc: RendererCreateDesc,
    ) -> Result<Self, Box<dyn Error>> {
        let app_name    = CString::new(create_desc.application_name)?;
        let engine_name = CString::new("Monarch")?;

        let app_info = vk::ApplicationInfo::builder()
            .application_name(&app_name)
            .application_version(create_desc.application_version)
            .engine_name(&engine_name)
            .engine_version(0)
            .api_version(vk::make_api_version(0, 1, 3, 0))
            .build();

        let layer_names = if create_desc.enable_validation {
            vec![ CString::new("VK_LAYER_KHRONOS_validation")? ]
        } else {
            Vec::new()
        };

        let layers_names_raw: Vec<*const c_char> = layer_names
            .iter()
            .map(|raw_name| raw_name.as_ptr())
            .collect();

        let mut extension_names = create_desc.raw_display_handle
            .map_or(Vec::new(), |handle| {
                ash_window::enumerate_required_extensions(handle)
                    .unwrap()
                    .to_vec()
            });

        extension_names.push(DebugUtils::name().as_ptr());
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

        let create_info = vk::InstanceCreateInfo::builder()
            .application_info(&app_info)
            .enabled_layer_names(&layers_names_raw)
            .enabled_extension_names(&extension_names)
            .flags(create_flags)
            .build();

        let entry    = ash::Entry::linked();
        let instance = unsafe { entry.create_instance(&create_info, None)? };

        let debug_info = vk::DebugUtilsMessengerCreateInfoEXT::builder()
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
            .pfn_user_callback(Some(vulkan_debug_callback))
            .build();

        let debug_utils_loader = DebugUtils::new(&entry, &instance);
        let debug_callback = unsafe {
            debug_utils_loader
                .create_debug_utils_messenger(&debug_info, None)
                .unwrap()
        };

        Ok(VulkanRenderer {
            entry,
            instance,
            debug_utils_loader,
            debug_callback,
        })
    }

    #[allow(refining_impl_trait)]
    fn create_surface<W: HasRawWindowHandle + HasRawDisplayHandle>(
        &self,
        window_handle: &W,
    ) -> Result<VulkanSurface, Box<dyn Error>> {
        let surface = unsafe {
            ash_window::create_surface(
                &self.entry,
                &self.instance,
                window_handle.raw_display_handle(),
                window_handle.raw_window_handle(),
                None,
            ).unwrap()
        };

        Ok(VulkanSurface {
            surface_loader: Surface::new(&self.entry, &self.instance),
            surface,
        })
    }

    fn enumerate_devices(
        &self,
        surface: Option<&VulkanSurface>,
    ) -> Result<Vec<DeviceDetails>, Box<dyn Error>> {
        let physical_devices = unsafe {
            self.instance
                .enumerate_physical_devices()
                .expect("Physical device error")
        };

        let details = physical_devices
            .iter()
            .map(|device| unsafe {
                let device_properties = self.instance.get_physical_device_properties(*device);
                let device_features   = self.instance.get_physical_device_features(*device);
                let queue_families    = self.instance.get_physical_device_queue_family_properties(*device);
                let supports_surface  = surface.map(|surface| {
                    queue_families.iter().enumerate().any(|(idx, _queue)| {
                        surface.surface_loader.get_physical_device_surface_support(
                            *device,
                            idx as u32,
                            surface.surface,
                        ).unwrap()
                    })
                });

                let device_name: String = device_properties.device_name
                    .iter()
                    .map(|&c| c as u8 as char)
                    .take_while(|&c| c != '\0')
                    .collect();

                DeviceDetails {
                    device_name,
                    device_type: device_properties.device_type.into(),
                    device_id:   device_properties.device_id,
                    vendor_id:   device_properties.vendor_id,

                    supports_surface,
                    supports_graphics:       queue_families.iter().any(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS)),
                    supports_compute:        queue_families.iter().any(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE)),
                    supports_transfer:       queue_families.iter().any(|q| q.queue_flags.contains(vk::QueueFlags::TRANSFER)),
                    supports_sparse_binding: queue_families.iter().any(|q| q.queue_flags.contains(vk::QueueFlags::SPARSE_BINDING)),

                    multi_viewport:      device_features.multi_viewport      != 0,
                    tessellation_shader: device_features.tessellation_shader != 0,
                    geometry_shader:     device_features.geometry_shader     != 0,
                }
            }).collect();

        Ok(details)
    }

    #[allow(refining_impl_trait)]
    fn create_device<const N: usize>(
        &self,
        create_desc: DeviceCreateDesc<N>,
    ) -> Result<VulkanDevice, Box<dyn Error>> {
        let physical_devices = unsafe {
            self.instance
                .enumerate_physical_devices()
                .expect("Physical device error")
        };

        let physical_device = physical_devices
            .iter()
            .find(|device| unsafe {
                let properties = self.instance.get_physical_device_properties(**device);
                properties.device_id == create_desc.device_id
            })
            .expect(&("Could not find device with id ".to_string() + &create_desc.device_id.to_string()));

        let mut dispatchers = create_desc.dispatchers.clone();
        let mut queue_slots = Vec::<(DispatchCapabilities, u32, u32, u32, Priority)>::new();
        let mut queue_families = 0;

        unsafe {
            self.instance
                .get_physical_device_queue_family_properties(*physical_device)
                .iter()
                .enumerate()
                .for_each(|(index, info)| {
                    println!("Queue family {}:", index);
                    println!("    Queue count: {}", info.queue_count);
                    println!("    Queue flags: {:?}", info.queue_flags);
                    println!("    Timestamp valid bits: {}", info.timestamp_valid_bits);
                    println!("    Min image transfer granularity: {:?}", info.min_image_transfer_granularity);

                    queue_families = index + 1;
                    (0..info.queue_count).for_each(|idx| {
                        let mut flags: DispatchCapabilities = info.queue_flags.into();
                        if flags.contains(DispatchCapabilities::Graphics) {
                            flags = flags.union(DispatchCapabilities::Present)
                        }
                        queue_slots.push((flags, index as u32, idx as u32, 0, Priority::Low));
                    });
                });
        }

        // More specific queue slots are sorted earlier in the array to ensure
        // they are filled before more general ones. Dispatchers are sorted
        // first by priority, then by capabilities in the opposite order to
        // queue slots.
        queue_slots.sort();
        dispatchers.sort();

        println!("Queue slots:");
        queue_slots.iter().for_each(|(capabilities, family, index, _, _)| {
            println!("    Capabilities: {:?}, Family: {}, Index: {}", capabilities, family, index);
        });

        // Insert each requested dispatcher into the available queue slots.
        // First try to fill the most specific slots, then move on to more
        // general ones. If all slots are filled, begin merging requested
        // dispatchers into the most specific slots they are capable of filling.
        println!("Frames:");
        for desc in dispatchers.iter() {
            println!("    Capabilities: {:?}, Priority: {:?}", desc.capabilities, desc.priority);
            let mut max_uses = 0;
            loop {
                let mut found_slot = false;
                let mut capable    = false;

                for i in 0..queue_slots.len() {
                    let slot = &mut queue_slots[i];
                    if slot.0.contains(desc.capabilities) {
                        capable = true;
                        if slot.3 <= max_uses {
                            slot.3 = max_uses + 1;
                            slot.4 = Priority::min(slot.4, desc.priority);
                            found_slot = true;
                            break;
                        }
                    }
                }

                if found_slot || !capable { break; }
                max_uses += 1;
            }
        }

        println!("Queue slot uses:");
        queue_slots.iter().for_each(|(capabilities, family, index, uses, priority)| {
            println!("    Capabilities: {:?}, Family: {}, Index: {}, Uses: {}, Priority: {:?}", capabilities, family, index, uses, priority);
        });

        // (Queue Family, Vec<Queue Priority>)
        let mut queue_priorities = (0..queue_families)
            .map(|idx| (idx, Vec::<f32>::new()))
            .collect::<Vec<_>>();

        queue_slots.iter()
            .filter(|slot| { slot.3 > 0 })
            .for_each(|slot| {
                let priorities = &mut queue_priorities[slot.1 as usize].1;
                priorities.push(slot.4.value());
            });

        println!("Queue priorities:");
        queue_priorities.iter().for_each(|(family, priorities)| {
            println!("    Family: {}, Priorities: {:?}", family, priorities);
        });

        panic!();

        let queue_create_infos = queue_priorities.iter()
            .map(|(idx, priorities)| {
                vk::DeviceQueueCreateInfo::builder()
                    .queue_family_index(*idx as _)
                    .queue_priorities(priorities)
                    .build()
            }).collect::<Vec<_>>();

        let device_extension_names_raw = [
            Swapchain::name().as_ptr(),
            DynamicRendering::name().as_ptr(),
            Synchronization2::name().as_ptr(),
        ];

        let features = vk::PhysicalDeviceFeatures::builder()
            .shader_clip_distance(true)
            .build();

        let mut dynamic_rendering_feature = vk::PhysicalDeviceDynamicRenderingFeatures::builder()
            .dynamic_rendering(true)
            .build();

        let mut synchronization2_feature = vk::PhysicalDeviceSynchronization2Features::builder()
            .synchronization2(true)
            .build();

        let device_create_info = vk::DeviceCreateInfo::builder()
            .queue_create_infos(&queue_create_infos)
            .enabled_extension_names(&device_extension_names_raw)
            .enabled_features(&features)
            .push_next(&mut dynamic_rendering_feature)
            .push_next(&mut synchronization2_feature)
            .build();

        let device = unsafe {
            Arc::new(self.instance.create_device(*physical_device, &device_create_info, None)?)
        };

        let memory_properties = unsafe {
            self.instance.get_physical_device_memory_properties(*physical_device)
        };

        let resources = Arc::new(RwLock::<DeviceResources>::default());
        let allocator = Allocator::new(AllocatorCreateDesc {
            device: VulkanAllocator::new(
                self.instance.clone(),
                device.clone(),
                physical_device,
            ),
            buffer_device_address: false,
            allocation_sizes: Default::default(),
        });

        let mut family_queues = (0..queue_families).map(|_| 0).collect::<Vec<_>>();
        queue_slots.iter()
            .filter(|slot| { slot.3 > 0 })
            .for_each(|slot| {
                let priorities = &mut queue_priorities[slot.1 as usize].1;
                priorities.push(slot.4.value());
            });

        let dispatchers = queue_slots.iter()
            .filter(|slot| { slot.3 > 0 })
            .map(|slot| {
                let queue_idx = family_queues[slot.1 as usize];
                let queue     = unsafe { device.get_device_queue(slot.1 as _, queue_idx as _) };
                family_queues[slot.1 as usize] += 1;

                let frames = (0..4).map(|_| {
                    let command_pool = unsafe {
                        device.create_command_pool(
                            &vk::CommandPoolCreateInfo::builder()
                                .queue_family_index(slot.1 as _)
                                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                            None,
                        ).unwrap()
                    };

                    let primary_buffers = (0..4).into_iter().map(|_| {
                        unsafe {
                            device.allocate_command_buffers(
                                &vk::CommandBufferAllocateInfo::builder()
                                    .command_pool(command_pool)
                                    .level(vk::CommandBufferLevel::PRIMARY)
                                    .command_buffer_count(1),
                            ).unwrap()[0]
                        }
                    }).collect::<Vec<_>>();

                    let (image_acquired, render_finished, in_flight_fence) = unsafe {
                        (
                            device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                            device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                            device.create_fence(&vk::FenceCreateInfo::builder().flags(vk::FenceCreateFlags::SIGNALED).build(), None)?,
                        )
                    };

                    let mut resource_writer = resources.write().unwrap();
                    let image_acquired  = Handle::new(resource_writer.semaphores.insert(image_acquired));
                    let render_finished = Handle::new(resource_writer.semaphores.insert(render_finished));

                    Ok(VulkanDispatchFrame {
                        command_pool,
                        primary_buffers,
                        secondary_buffers: Vec::new(),
                        sync_objects: SyncObjects {
                            image_acquired,
                            render_finished,
                            in_flight_fence,
                        },
                    })
                }).collect::<Result<Vec<_>, Box<dyn Error>>>()?;

                Ok(VulkanDispatcher {
                    device:       device.clone(),
                    resources:    resources.clone(),
                    capabilities: slot.0,
                    priority:     slot.4,
                    queue,
                    family_index: slot.1,
                    queue_index:  queue_idx,
                    temp_allocator: TempAllocator {
                        blocks:      Vec::new(),
                        unused:      Vec::new(),
                        block_size:  64 * 1024 * 1024, // 64MB blocks
                        byte_offset: 0,
                    },
                    frames,
                    frame_index: 0,
                })
            }).collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        Ok(VulkanDevice {
            device:          device.clone(),
            physical_device: *physical_device,
            memory_properties,
            swapchain_info: None,
            resources,
            allocator,
            dispatchers,
        })
    }

    fn get_surface_capabilities(
        &self,
        surface: &VulkanSurface,
        device:  &VulkanDevice,
    ) -> Result<SurfaceDetails, Box<dyn Error>> {
        let surface_formats = unsafe {
            surface.surface_loader.get_physical_device_surface_formats(device.physical_device, surface.surface)?
        };

        let surface_capabilities = unsafe {
            surface.surface_loader.get_physical_device_surface_capabilities(device.physical_device, surface.surface)?
        };
        
        let present_modes = unsafe {
            surface.surface_loader.get_physical_device_surface_present_modes(device.physical_device, surface.surface)?
        };

        let mut usages = Vec::new();
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
            usages.push(ImageUsage::Color);
        }
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT) {
            usages.push(ImageUsage::DepthStencil);
        }
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::SAMPLED) {
            usages.push(ImageUsage::Sampled);
        }
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::STORAGE) {
            usages.push(ImageUsage::Storage);
        }
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSFER_SRC) {
            usages.push(ImageUsage::TransferSrc);
        }                                                      
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSFER_DST) {
            usages.push(ImageUsage::TransferDst);
        }
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSIENT_ATTACHMENT) {
            usages.push(ImageUsage::Transient);
        }
        if surface_capabilities.supported_usage_flags.contains(vk::ImageUsageFlags::INPUT_ATTACHMENT) {
            usages.push(ImageUsage::Input);
        }

        Ok(SurfaceDetails {
            supported_formats: surface_formats.iter().map(|format| format.format.into()).collect(),
            supported_usages:  usages,
            present_modes:     present_modes.iter().map(|mode| (*mode).into()).collect(),
            min_image_count:   surface_capabilities.min_image_count,
            max_image_count:   surface_capabilities.max_image_count,
            min_extent:        surface_capabilities.min_image_extent.into(),
            max_extent:        surface_capabilities.max_image_extent.into(),
            current_extent:    surface_capabilities.current_extent.into(),
        })
    }

    #[allow(refining_impl_trait)]
    fn create_swapchain<'a>(
        &self,
        create_desc: SwapchainCreateDesc<'a, VulkanDevice, VulkanSurface, VulkanSwapchain>
    ) -> Result<VulkanSwapchain, Box<dyn Error>> {
        let device:  &mut VulkanDevice = create_desc.device.try_into()?;
        let surface: &VulkanSurface    = create_desc.surface.try_into()?;
        let old_swapchain: Option<&VulkanSwapchain> = create_desc.old_swapchain
            .map(|swapchain| swapchain.try_into())
            .transpose()?;

        let surface_formats = unsafe {
            surface.surface_loader.get_physical_device_surface_formats(
                device.physical_device,
                surface.surface,
            )?
        };

        let selected_format = surface_formats.iter().find(|format| {
            format.format == create_desc.format.into()
        }).expect("Could not find suitable surface format");

        let swapchain_loader = Swapchain::new(&self.instance, &device.device);
        let swapchain_builder = vk::SwapchainCreateInfoKHR::builder()
            .surface(surface.surface)
            .min_image_count(create_desc.image_count)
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
            swapchain_builder.old_swapchain(old_swapchain.swapchain_info.swapchain)
        } else {
            swapchain_builder
        }.build();

        let swapchain = unsafe {
            swapchain_loader.create_swapchain(&swapchain_create_info, None).unwrap()
        };

        let mut resources = device.resources.write().unwrap();
        let present_images = unsafe { swapchain_loader.get_swapchain_images(swapchain).unwrap() };
        let swapchain_images: Vec<_> = present_images
            .iter()
            .enumerate()
            .map(|(idx, image)| {
                let create_view_info = vk::ImageViewCreateInfo::builder()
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
                    .image(*image)
                    .build();

                let image_view = unsafe {
                    device.device.create_image_view(&create_view_info, None).unwrap()
                };

                let vulkan_texture = VkTexture {
                    image: image.clone(),
                    image_view,
                    format:          create_desc.format.into(),
                    sampler:         None,
                    allocation:      None,
                    swapchain_image: true,
                };

                let image_key    = resources.textures.insert(vulkan_texture);
                let image_handle = Handle::new(image_key);

                SwapchainImage {
                    image: image.clone(),
                    image_handle,
                    image_view,
                    image_extent: create_desc.extent.into(),
                    image_index:  idx as _,
                }
            }).collect();

        let swapchain_info = Arc::new(SwapchainInfo {
            swapchain_loader: swapchain_loader.clone(),
            swapchain,
        });

        device.swapchain_info = Some(swapchain_info.clone());

        Ok(VulkanSwapchain {
            image_format:  create_desc.format.into(),
            image_usage:   create_desc.usage.into(),
            image_extent:  create_desc.extent.into(),
            images:        swapchain_images,
            swapchain_info,
        })
    }
}

impl Drop for VulkanRenderer {
    fn drop(&mut self) {
        unsafe {
            self.debug_utils_loader
                .destroy_debug_utils_messenger(self.debug_callback, None);
            self.instance.destroy_instance(None);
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
    let message_id_number: i32 = callback_data.message_id_number as i32;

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

    println!(
        "[{:?}] ({:?} - {} [{}]): {}\n",
        message_severity,
        message_type,
        message_id_name,
        &message_id_number.to_string(),
        message,
    );

    vk::FALSE
}
