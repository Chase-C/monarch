use std::sync::Arc;

use ash::vk;
//use std::marker::PhantomData;
//use std::ptr;

use super::{
    device::VulkanDevice,
    super::types,
};

// use super::types::{
//     VkBuffer,
//     VkImage,
// };

// A trait for objects implementing a low level rendering API to abstract over Vulkan, Metal, and
// DirectX12.
/*
pub trait Renderer {
    fn create_pipeline(
        &self,
        device: &DeviceStuff,
        renderpass: &types::Renderpass,
    ) -> Result<types::Pipeline, Box<dyn Error>>;
    fn create_descriptor_set(
        &self,
        device: &DeviceStuff,
        uniform_buffer: &types::UniformBuffer,
    ) -> Result<types::DescriptorSet, Box<dyn Error>>;
    fn create_descriptor_pool(
        &self,
        device: &DeviceStuff,
    ) -> Result<types::DescriptorPool, Box<dyn Error>>;
    fn create_descriptor_set_layout(
        &self,
        device: &DeviceStuff,
    ) -> Result<types::DescriptorSetLayout, Box<dyn Error>>;
    fn create_command_buffers(
        &self,
        device: &DeviceStuff,
        framebuffers: &types::Framebuffers,
        renderpass: &types::Renderpass,
        pipeline: &types::Pipeline,
        vertex_buffer: &types::VertexBuffer,
        index_buffer: &types::IndexBuffer,
        descriptor_set: &types::DescriptorSet,
        swapchain: &types::Swapchain,
    ) -> Result<types::CommandBuffers, Box<dyn Error>>;
    fn create_sync_objects(
        &self,
        device: &DeviceStuff,
    ) -> Result<types::SyncObjects, Box<dyn Error>>;
    fn draw_frame(
        &self,
        device: &DeviceStuff,
        command_buffers: &types::CommandBuffers,
        swapchain: &types::Swapchain,
        sync_objects: &types::SyncObjects,
    ) -> Result<(), Box<dyn Error>>;
}
*/

pub struct ResourceManager {
    pub device_stuff: Arc<VulkanDevice>,

    pub command_pool:    vk::CommandPool,
    pub command_buffers: Vec<vk::CommandBuffer>,

    pub command_fence: vk::Fence,

    pub   present_complete_semaphore: vk::Semaphore,
    pub rendering_complete_semaphore: vk::Semaphore,
}

pub struct FrameData {
    pub command_pool:    vk::CommandPool,
    pub command_buffers: Vec<vk::CommandBuffer>,

    pub command_fence: vk::Fence,

    pub   present_complete_semaphore: vk::Semaphore,
    pub rendering_complete_semaphore: vk::Semaphore,
}

pub struct RenderPass {
    pub render_pass:  vk::RenderPass,
    pub framebuffers: Vec<vk::Framebuffer>,
}

impl ResourceManager {
    // Create a new RenderPass object
    pub fn create_render_pass(
        &self,
        render_pass_desc: &types::RenderPassDesc,
    ) -> RenderPass {
        let depth_attachment = vk::AttachmentDescription::builder()
            //.format(render_pass_desc.depth_target.format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(render_pass_desc.depth_target.load_op.into())
            .store_op(render_pass_desc.depth_target.store_op.into())
            .stencil_load_op(render_pass_desc.depth_target.stencil_load_op.into())
            .stencil_store_op(render_pass_desc.depth_target.stencil_store_op.into())
            .final_layout(render_pass_desc.depth_target.next_usage.into())
            .build();

        let depth_attachment_ref = vk::AttachmentReference::builder()
            .attachment(0)
            .layout(render_pass_desc.depth_target.next_usage.into())
            .build();

        let mut attachments           = vec![ depth_attachment ];
        let mut color_attachment_refs = vec![ ];

        for (i, color_target) in render_pass_desc.color_targets.iter().enumerate() {
            let attachment = vk::AttachmentDescription::builder()
                //.format(render_pass_desc.color_formats[i])
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(color_target.load_op.into())
                .store_op(color_target.store_op.into())
                .final_layout(color_target.next_usage.into())
                .build();

            let reference = vk::AttachmentReference::builder()
                .attachment((i + 1) as u32)
                .layout(color_target.next_usage.into())
                .build();

            attachments.push(attachment);
            color_attachment_refs.push(reference);
        }

        let dependencies = [
            vk::SubpassDependency {
                src_subpass: vk::SUBPASS_EXTERNAL,
                src_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                dst_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_READ
                    | vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                dst_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                ..Default::default()
            },
        ];

        let subpass = vk::SubpassDescription::builder()
            .color_attachments(&color_attachment_refs)
            .depth_stencil_attachment(&depth_attachment_ref)
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .build();

        let render_pass_create_info = vk::RenderPassCreateInfo::builder()
            .attachments(&attachments)
            .subpasses(std::slice::from_ref(&subpass))
            .dependencies(&dependencies)
            .build();

        let render_pass = unsafe {
            self.device_stuff
                .device
                .create_render_pass(&render_pass_create_info, None)
                .unwrap()
        };

        /*
        let framebuffers: Vec<vk::Framebuffer> = swapchain_stuff
            .present_image_views
            .iter()
            .map(|&present_image_view| {
                let framebuffer_attachments = [present_image_view, depth_image_view];
                let frame_buffer_create_info = vk::FramebufferCreateInfo::builder()
                    .render_pass(renderpass)
                    .attachments(&framebuffer_attachments)
                    .width(surface_stuff.surface_resolution.width)
                    .height(surface_stuff.surface_resolution.height)
                    .layers(1)
                    .build();

                device_stuff
                    .device
                    .create_framebuffer(&frame_buffer_create_info, None)
                    .unwrap()
            })
            .collect();
        */
        todo!()
    }

    pub fn create_buffer(
        &self,
        buffer_desc: &types::BufferDesc,
    ) -> types::Handle<types::Buffer> {
        let buffer_create_info = vk::BufferCreateInfo::builder()
            .size(buffer_desc.size as u64)
            .usage(buffer_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe {
            self.device_stuff
                .device
                .create_buffer(&buffer_create_info, None)
                .unwrap()
        };

        let requirements = unsafe {
            self.device_stuff.device.get_buffer_memory_requirements(buffer)
        };

        /*
        let allocation = self.device_stuff
            .allocator
            .allocate(&AllocationCreateDesc {
                name: &buffer_desc.debug_name.unwrap_or("Unnamed Buffer".into()),
                requirements,
                location: buffer_desc.location.into(),
                linear: true,
            }).unwrap();

        unsafe {
            self.device_stuff
                .device
                .bind_buffer_memory(buffer, allocation.memory(), allocation.offset())
                .unwrap()
        };

        let mapped_ptr = if buffer_desc.location == types::MemoryLocation::GpuOnly {
            ptr::null_mut()
        } else {
            allocation.mapped_ptr().unwrap().as_ptr() as *mut u8
        };

        let vk_buffer = VkBuffer {
            buffer,
            allocation: Some(allocation),
            mapped_ptr,
            size: buffer_desc.size as u64,
        };

        let key = self.device_stuff.objects.buffers.insert(vk_buffer);
        types::Handle::new(key)
            */
        todo!()
    }

    pub fn create_texture(
        &self,
        image_desc: &types::TextureDesc,
    ) -> types::Handle<types::Texture> {
        let (image_type, view_type) = if image_desc.dimensions[2] > 1 {
            (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D)
        } else if image_desc.dimensions[1] > 1 {
            (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D)
        } else {
            (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D)
        };

        let image_create_info = vk::ImageCreateInfo::builder()
            .image_type(image_type)
            .format(image_desc.format.into())
            .extent(vk::Extent3D {
                width:  image_desc.dimensions[0],
                height: image_desc.dimensions[1],
                depth:  image_desc.dimensions[2],
            })
            .mip_levels(image_desc.mip_levels)
            //.array_layers(image_desc.array_layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(image_desc.usage.into())
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        let image = unsafe {
            self.device_stuff
                .device
                .create_image(&image_create_info, None)
                .unwrap()
        };

        let requirements = unsafe {
            self.device_stuff
                .device
                .get_image_memory_requirements(image)
        };

        /*
        let mut allocation = self.device_stuff
            .allocator
            .allocate(&AllocationCreateDesc {
                name: &image_desc.debug_name.unwrap_or("Unnamed Image".into()),
                requirements,
                location: gpu_allocator::MemoryLocation::GpuOnly,
                linear: false,
            })
            .unwrap();

        unsafe {
            self.device_stuff
                .device
                .bind_image_memory(image, allocation.memory(), allocation.offset())
                .unwrap()
        };

        let image_view_create_info = vk::ImageViewCreateInfo::builder()
            .image(image)
            .view_type(view_type)
            .format(image_desc.format.into())
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: image_desc.mip_levels,
                base_array_layer: 0,
                layer_count: 1,
            });

        let image_view = unsafe {
            self.device_stuff
                .device
                .create_image_view(&image_view_create_info, None)
                .unwrap()
        };

        let sampler = image_desc.sampler.map(|sampler_desc| {
            let sampler_create_info = vk::SamplerCreateInfo::builder()
                .mag_filter(sampler_desc.mag_filter.into())
                .min_filter(sampler_desc.min_filter.into())
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .address_mode_u(sampler_desc.wrap_mode.into())
                .address_mode_v(sampler_desc.wrap_mode.into())
                .address_mode_w(sampler_desc.wrap_mode.into())
                .anisotropy_enable(sampler_desc.enable_anisotropy)
                .max_anisotropy(16.0)
                .border_color(vk::BorderColor::INT_OPAQUE_BLACK)
                .unnormalized_coordinates(false)
                .compare_enable(sampler_desc.compare_op.is_some())
                .compare_op(sampler_desc.compare_op.unwrap_or(types::CompareOp::Always).into())
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .min_lod(0.0)
                .max_lod(0.0)
                .mip_lod_bias(0.0);

            unsafe {
                self.device_stuff
                    .device
                    .create_sampler(&sampler_create_info, None)
                    .unwrap()
            }
        });

        let vk_image = VkImage {
            image,
            image_view,
            sampler,
            allocation: Some(allocation),
        };

        let key = self.device_stuff.objects.images.insert(vk_image);
        types::Handle { key, _type: PhantomData }
            */
        todo!()
    }

    pub fn upload_texture(
        &self,
        upload_desc: &types::TextureUploadDesc,
    ) {
        todo!()
    }

    pub fn record_submit_commandbuffer<F: FnOnce(&ash::Device, vk::CommandBuffer)>(
        &self,
        wait_mask: &[vk::PipelineStageFlags],
        f: F,
    ) {
        unsafe {
            self.device_stuff
                .device
                .wait_for_fences(&[self.command_fence], true, std::u64::MAX)
                .expect("Wait for fence failed.");

            self.device_stuff
                .device
                .reset_fences(&[self.command_fence])
                .expect("Reset fences failed.");

            self.device_stuff
                .device
                .reset_command_pool(self.command_pool, vk::CommandPoolResetFlags::empty())
                .expect("Reset command pool failed.");

            let command_buffer_begin_info = vk::CommandBufferBeginInfo::builder()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)
                .build();

            /*
            self.device_stuff
                .device
                .begin_command_buffer(self.command_buffer, &command_buffer_begin_info)
                .expect("Begin commandbuffer");

            f(&self.device_stuff.device, self.command_buffer);

            self.device_stuff
                .device
                .end_command_buffer(self.command_buffer)
                .expect("End commandbuffer");

            let command_buffers = vec![self.command_buffer];

            let submit_info = vk::SubmitInfo::builder()
                .wait_semaphores(&[self.present_complete_semaphore])
                .wait_dst_stage_mask(wait_mask)
                .command_buffers(&command_buffers)
                .signal_semaphores(&[self.rendering_complete_semaphore])
                .build();

            self.device_stuff
                .device
                .queue_submit(
                    self.device_stuff.queue,
                    &[submit_info],
                    self.command_fence,
                )
                .expect("Queue submit failed.");
            */
            todo!()
        }
    }
}

impl Drop for ResourceManager {
    fn drop(&mut self) {
        unsafe {
            self.device_stuff
                .device
                .destroy_command_pool(self.command_pool, None);
        }
    }
}
