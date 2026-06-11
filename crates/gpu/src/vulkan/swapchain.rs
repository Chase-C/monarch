use ash::khr::swapchain;
use ash::vk;
use log::{debug, warn};

use std::sync::{Arc, RwLock, atomic};

use super::{VulkanApi, instance::DeviceContext, surface::SurfaceShared};
use crate::{gpu::Swapchain, types};

#[derive(Clone)]
pub struct VulkanSwapchain {
    pub(crate) shared: Arc<SwapchainShared>,
}

pub(crate) struct SwapchainShared {
    pub(crate) device: Arc<DeviceContext>,
    pub(crate) _surface: Arc<SurfaceShared>,
    pub(crate) swapchain_loader: swapchain::Device,
    pub(crate) swapchain: vk::SwapchainKHR,
    pub(crate) image_format: vk::Format,
    pub(crate) image_usage: vk::ImageUsageFlags,
    pub(crate) image_extent: vk::Extent2D,
    pub(crate) image_count: usize,
    pub(crate) images: RwLock<Vec<SwapchainImage>>,
    pub(crate) recreated: atomic::AtomicBool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SwapchainImage {
    pub(crate) image: vk::Image,
    pub(crate) image_handle: types::Handle<types::Texture>,
    pub(crate) image_view: vk::ImageView,
    pub(crate) image_extent: vk::Extent2D,
    pub(crate) image_index: u32,
    pub(crate) image_rendered: vk::Semaphore,
}

impl Swapchain for VulkanSwapchain {
    type A = VulkanApi;

    fn image_format(&self) -> types::ImageFormat {
        self.shared.image_format.into()
    }

    fn image_usage(&self) -> types::ImageUsage {
        self.shared.image_usage.into()
    }

    fn extent(&self) -> types::Extent2D<u32> {
        types::Extent2D {
            width: self.shared.image_extent.width,
            height: self.shared.image_extent.height,
        }
    }
}

impl SwapchainShared {
    pub(crate) fn acquire_image(
        &self,
        acquire_semaphore: &vk::Semaphore,
    ) -> Result<SwapchainImage, types::SwapchainError> {
        let (image_index, suboptimal) = unsafe {
            self.swapchain_loader
                .acquire_next_image(self.swapchain, u64::MAX, *acquire_semaphore, vk::Fence::null())
                .map_err(types::SwapchainError::from_vk)?
        };

        // A suboptimal acquire still acquired an image and committed to signaling
        // the semaphore, so it must be treated as success — the caller renders and
        // presents this frame, and present reports `Suboptimal` for recreation.
        if suboptimal {
            warn!("Swapchain image acquired in suboptimal state");
        }

        let mut images = self.images.write().expect("swapchain images lock poisoned");

        if let Some(index) = images.iter().position(|image| image.image_index == image_index) {
            Ok(images.swap_remove(index))
        } else {
            Err(types::SwapchainError::InvalidHandle {
                kind: types::ResourceKind::SwapchainImage,
            })
        }
    }

    pub(crate) fn push_image(
        &self,
        image: SwapchainImage,
    ) -> Result<(), types::SwapchainError> {
        let mut images = self.images.write().expect("swapchain images lock poisoned");

        images.push(image);
        Ok(())
    }
}

impl Drop for SwapchainShared {
    fn drop(&mut self) {
        debug!("Dropping Vulkan swapchain");
        let recreated = self.recreated.load(atomic::Ordering::Relaxed);
        let images = self.images.read().expect("swapchain images lock poisoned");
        unsafe {
            self.device.handles.device.device_wait_idle().unwrap();
            if !recreated {
                for image in images.iter() {
                    self.device.handles.device.destroy_image_view(image.image_view, None);
                    self.device.handles.device.destroy_semaphore(image.image_rendered, None);
                }
            }

            self.swapchain_loader.destroy_swapchain(self.swapchain, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use raw_window_handle::HasDisplayHandle;
    use winit::event_loop::EventLoop;
    use winit::platform::wayland::EventLoopBuilderExtWayland;
    use winit::platform::x11::EventLoopBuilderExtX11;
    use winit::window::Window;

    use crate::gpu::{Api, Instance};
    use crate::types::{
        DeviceCreateDesc, DispatchCapabilities, DispatcherDesc, Extent2D, InstanceCreateDesc, SwapchainCreateDesc,
    };
    use crate::vulkan::VulkanApi;

    /// Issue 04 acceptance criterion: the texture registry must not grow
    /// across swapchain recreations (the recreate path must remove the old
    /// swapchain's `TextureMetadata` entries).
    ///
    /// GPU-gated: requires a display and a Vulkan device. Run with
    /// `cargo test -p monarch-gpu -- --ignored`.
    #[test]
    #[ignore = "requires a display and a Vulkan device"]
    fn texture_registry_stable_across_swapchain_recreations() {
        let mut builder = EventLoop::builder();
        EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
        EventLoopBuilderExtWayland::with_any_thread(&mut builder, true);
        let event_loop = builder.build().expect("Failed to create event loop");
        #[allow(deprecated)]
        let window = event_loop
            .create_window(Window::default_attributes().with_title("swapchain recreation test"))
            .expect("Failed to create window");

        let instance = VulkanApi::initialize(InstanceCreateDesc {
            application_name: "swapchain_recreation_test",
            application_version: 1,
            raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
            enable_validation: true,
            ..Default::default()
        })
        .expect("Failed to initialize instance");

        let surface = instance.create_surface(&window).expect("Failed to create surface");
        let devices = instance
            .enumerate_devices(Some(&surface))
            .expect("Failed to enumerate devices");
        let selected = devices.first().expect("No suitable device");

        let device_resources = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Present,
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                ..Default::default()
            })
            .expect("Failed to create device");
        let resource_manager = device_resources.resource_manager;

        let size = window.inner_size();
        let extent = Extent2D {
            width: size.width,
            height: size.height,
        };

        let mut desc = SwapchainCreateDesc::new(resource_manager.clone(), surface.clone());
        desc.extent = extent;
        let mut swapchain = instance.create_swapchain(desc).expect("Failed to create swapchain");

        let texture_count =
            || resource_manager.device.resources.read().expect("resource registry lock poisoned").textures.len();
        let baseline = texture_count();

        for recreation in 0..4 {
            let mut desc = SwapchainCreateDesc::new(resource_manager.clone(), surface.clone());
            desc.extent = extent;
            desc.old_swapchain = Some(swapchain);
            swapchain = instance.create_swapchain(desc).expect("Failed to recreate swapchain");

            assert_eq!(
                texture_count(),
                baseline,
                "texture registry size changed after recreation {recreation}"
            );
        }
    }
}
