use ash::vk;
use log::debug;
use std::error::Error;
use std::sync::RwLock;

use crate::{
    allocate::{ allocator::AllocatorCreateDesc, Allocator },
    monarch::MonarchDevice,
    temp_allocator::TempAllocator,
    types::{ DispatchCapabilities, DispatcherList, Handle, Priority },
};

use super::{
    allocate::VulkanAllocator,
    dispatcher::{SyncObjects, VulkanDispatchFrame, VulkanDispatcher},
    resource_manager::{VulkanResourceManager, VulkanResources},
};

pub struct VulkanDevice<'a, L: DispatcherList> {
    pub(crate) instance:          &'a ash::Instance,
    pub(crate) device:            ash::Device,
    pub(crate) physical_device:   vk::PhysicalDevice,
    pub(crate) memory_properties: vk::PhysicalDeviceMemoryProperties,
    pub(crate) resources:         RwLock<VulkanResources>,
    pub(crate) queue_slots:       Vec<DispatchQueueDesc>,
    pub(crate) phantom:           std::marker::PhantomData<L>,
}

pub(crate) struct DispatchQueueDesc {
    pub(crate) queue_family: u32,
    pub(crate) queue_index:  u32,
    pub(crate) capabilities: DispatchCapabilities,
    pub(crate) priority:     Priority,
}

impl<'a, L: DispatcherList> MonarchDevice<L> for VulkanDevice<'a, L> {
    type ResourceManager<'b>    = VulkanResourceManager<'b> where Self: 'b;
    type InternalDispatcher<'b> = VulkanDispatcher<'b> where Self: 'b;

    fn device_resources<'b, 's: 'b>(
        &'s mut self,
    ) -> Result<(
        Self::ResourceManager<'b>,
        L::Output<'b, Self::InternalDispatcher<'b>>,
    ), Box<dyn Error>> {
        let dispatchers = self.queue_slots.iter()
            .map(|slot| {
                let queue = unsafe {
                    self.device.get_device_queue(slot.queue_family as _, slot.queue_index as _)
                };

                let frames = (0..4).map(|_| {
                    let command_pool = unsafe {
                        self.device.create_command_pool(
                            &vk::CommandPoolCreateInfo::default()
                                .queue_family_index(slot.queue_family as _)
                                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                            None,
                        ).unwrap()
                    };

                    let primary_buffers = (0..4).into_iter().map(|_| {
                        unsafe {
                            self.device.allocate_command_buffers(
                                &vk::CommandBufferAllocateInfo::default()
                                    .command_pool(command_pool)
                                    .level(vk::CommandBufferLevel::PRIMARY)
                                    .command_buffer_count(1),
                            ).unwrap()[0]
                        }
                    }).collect::<Vec<_>>();

                    let (image_acquired, render_finished, in_flight_fence) = unsafe {
                        (
                            self.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                            self.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                            self.device.create_fence(&vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED), None)?,
                        )
                    };

                    let mut resource_writer = self.resources.write().unwrap();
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
                    device:       &self.device,
                    resources:    &self.resources,
                    capabilities: slot.capabilities,
                    priority:     slot.priority,
                    queue,
                    family_index: slot.queue_family,
                    queue_index:  slot.queue_index,
                    temp_allocator: TempAllocator {
                        blocks:      Vec::new(),
                        unused:      Vec::new(),
                        block_size:  64 * 1024 * 1024, // 64MB blocks
                        byte_offset: 0,
                    },
                    frames,
                    frame_index: 0,
                })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        let allocator = Allocator::new(AllocatorCreateDesc {
            device: VulkanAllocator::new(
                self.instance.clone(),
                &self.device,
                self.physical_device,
            ),
            buffer_device_address: false,
            allocation_sizes: Default::default(),
        });

        let typed_dispatchers = L::build_output(dispatchers);
        let resource_manager = VulkanResourceManager {
            allocator,
            device:            &self.device,
            physical_device:   self.physical_device,
            memory_properties: self.memory_properties,
            resources:         &self.resources,
        };

        Ok((resource_manager, typed_dispatchers))
    }
}

impl<'a, L: DispatcherList> Drop for VulkanDevice<'a, L> {
    fn drop(&mut self) {
        unsafe {
            debug!("Dropping VulkanDevice");
            self.device.device_wait_idle().unwrap();

            let resources = self.resources.write().unwrap();
            resources.shaders.iter().for_each(|(_, shader)| {
                shader.shader_modules.iter().for_each(|module| {
                    self.device.destroy_shader_module(*module, None);
                });
                self.device.destroy_pipeline_layout(shader.pipeline_layout, None);
                self.device.destroy_pipeline(shader.pipeline, None);
            });

            resources.buffers.iter().for_each(|(_, buffer)| {
                self.device.destroy_buffer(buffer.buffer, None);
            });

            resources.textures.iter().for_each(|(_, texture)| {
                self.device.destroy_image_view(texture.image_view, None);
                if let Some(sampler) = texture.sampler {
                    self.device.destroy_sampler(sampler, None);
                }
                if !texture.swapchain_image {
                    self.device.destroy_image(texture.image, None);
                }
            });

            resources.bind_group_layouts.iter().for_each(|(_, layout)| {
                self.device.destroy_descriptor_set_layout(layout.descriptor_set_layout, None);
            });

            resources.bind_groups.iter().for_each(|(_, group)| {
                self.device.destroy_descriptor_pool(group.descriptor_pool, None);
            });

            resources.semaphores.iter().for_each(|(_, semaphore)| {
                self.device.destroy_semaphore(*semaphore, None);
            });

            self.device.destroy_device(None);
        }
    }
}
