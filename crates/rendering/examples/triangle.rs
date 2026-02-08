//! Basic triangle example using monarch-renderer.
//!
//! This example demonstrates the simplified API provided by monarch-renderer.
//! The triangle vertices are hardcoded in the vertex shader.
//!
//! Note: The renderer now takes pre-created GPU resources rather than
//! creating them internally. This example shows the full initialization flow.

use log::{debug, info, LevelFilter};
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use monarch_gpu::{
    traits::{Instance, ResourceManager},
    types::commands::DrawDesc,
    VulkanApi,
};
use monarch_rendering::{DefaultRenderer, Material, Renderer, RendererDesc, SwapchainPassDesc};

struct AppState {
    renderer: DefaultRenderer<VulkanApi>,
    material: Material,
    _window: Window,
}

struct App {
    state: Option<AppState>,
    frame: u32,
}

impl winit::application::ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let title = "Monarch Render Triangle Example";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
            .with_resizable(false);

        let window = event_loop.create_window(window_attrs).unwrap();

        // Initialize GPU resources manually
        let instance = <VulkanApi as monarch_gpu::Api>::initialize(monarch_gpu::InstanceCreateDesc {
            application_name: title,
            application_version: 1,
            raw_display_handle: Some(
                winit::raw_window_handle::HasDisplayHandle::display_handle(&window)
                    .unwrap()
                    .as_raw(),
            ),
            enable_validation: cfg!(debug_assertions),
        })
        .expect("Failed to initialize GPU");

        let surface = instance
            .create_surface(&window)
            .expect("Failed to create surface");

        let devices = instance
            .enumerate_devices(Some(&surface))
            .expect("Failed to enumerate devices");

        let device_details = devices
            .iter()
            .find(|d| d.supports_graphics)
            .expect("No suitable GPU device found");

        let device_resources = instance
            .create_device(monarch_gpu::DeviceCreateDesc {
                device_id: device_details.device_id,
                dispatcher_descs: &[monarch_gpu::DispatcherDesc {
                    capabilities: monarch_gpu::DispatchCapabilities::Graphics
                        | monarch_gpu::DispatchCapabilities::Present
                        | monarch_gpu::DispatchCapabilities::Transfer,
                    priority: monarch_gpu::Priority::Medium,
                }],
                ..Default::default()
            })
            .expect("Failed to create device");

        let mut resource_manager = device_resources.resource_manager;
        let dispatcher = device_resources
            .dispatchers
            .into_iter()
            .next()
            .expect("No dispatcher created");

        let swapchain = instance
            .create_swapchain(monarch_gpu::types::presentation::SwapchainCreateDesc::new(
                resource_manager.clone(),
                surface,
            ))
            .expect("Failed to create swapchain");

        let renderer = DefaultRenderer::<VulkanApi>::new(RendererDesc {
            resource_manager: resource_manager.clone(),
            swapchain,
            dispatcher,
        });

        // Get swapchain format before borrowing resource manager
        let swapchain_format = renderer.swapchain_format();

        // Create shader pipeline
        let shader = resource_manager
            .create_shader(&monarch_gpu::ShaderDesc {
                debug_name: Some("triangle".to_string()),
                pipeline_type: monarch_gpu::PipelineType::Graphics,
                stages: &[
                    monarch_gpu::ShaderEntry {
                        stage: monarch_gpu::ShaderStage::Vertex,
                        byte_code: include_bytes!(
                            "../../gpu/examples/shaders/bin/triangle.vert.spv"
                        ),
                        ..Default::default()
                    },
                    monarch_gpu::ShaderEntry {
                        stage: monarch_gpu::ShaderStage::Fragment,
                        byte_code: include_bytes!(
                            "../../gpu/examples/shaders/bin/triangle.frag.spv"
                        ),
                        ..Default::default()
                    },
                ],
                graphics_state: Some(monarch_gpu::GraphicsStateDesc {
                    color_formats: &[swapchain_format],
                    ..Default::default()
                }),
            })
            .expect("Failed to create shader");

        let material = Material::from_pipeline(shader);

        self.state = Some(AppState {
            renderer,
            material,
            _window: window,
        });
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                debug!("Closing window");
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if self.frame % 60 == 0 {
                    info!("Frame: {}", self.frame);
                }
                self.frame += 1;

                let state = self.state.as_mut().unwrap();

                // Begin frame
                let frame = state
                    .renderer
                    .begin_frame()
                    .expect("Failed to begin frame");

                // Begin render pass and draw
                {
                    let pass = frame
                        .begin_swapchain_pass(SwapchainPassDesc::default())
                        .expect("Failed to begin render pass");

                    pass.draw(&DrawDesc {
                        shader: state.material.pipeline(),
                        index_count: 3,
                        ..Default::default()
                    })
                    .expect("Failed to draw");
                }

                // Submit frame
                frame.submit().expect("Failed to submit frame");
            }
            _ => (),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder()
        .filter_level(LevelFilter::Debug)
        .try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App {
        state: None,
        frame: 0,
    };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
