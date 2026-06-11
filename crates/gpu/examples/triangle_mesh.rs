use log::{LevelFilter, debug, info};

use monarch_gpu::traits::*;

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

struct AppState<A: monarch_gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub _window: winit::window::Window,
}

struct App<A: monarch_gpu::Api> {
    pub state: Option<AppState<A>>,
    pub frame: u32,
}

impl<A: monarch_gpu::Api> winit::application::ApplicationHandler for App<A> {
    fn resumed(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
    ) {
        if self.state.is_none() {
            let title = "Monarch GPU Mesh Shader Triangle Example";
            let window_attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
                .with_resizable(false);

            let window = event_loop.create_window(window_attrs).unwrap();
            let instance = A::initialize(monarch_gpu::InstanceCreateDesc {
                application_name: title,
                application_version: 1,
                raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
                ..Default::default()
            })
            .expect("Failed to initialize Vulkan instance");

            let surface = instance.create_surface(&window).expect("Failed to create surface");
            let device_details = instance
                .enumerate_devices(Some(&surface))
                .expect("Failed to enumerate devices");
            let selected = device_details.first().expect("No suitable device");

            let monarch_gpu::DeviceResources {
                mut resource_manager,
                dispatchers,
                ..
            } = instance
                .create_device(monarch_gpu::DeviceCreateDesc {
                    device_id: selected.device_id,
                    dispatcher_descs: &[monarch_gpu::DispatcherDesc {
                        capabilities: monarch_gpu::DispatchCapabilities::Graphics
                            | monarch_gpu::DispatchCapabilities::Present,
                        priority: monarch_gpu::Priority::Medium,
                    }],
                    queue_families: Some(&selected.queue_families),
                    extensions: monarch_gpu::DeviceExtensions {
                        mesh_shaders: monarch_gpu::ExtensionPreference::Required,
                    },
                })
                .expect("Failed to create device");

            let dispatcher = dispatchers.into_iter().next().unwrap();

            info!("Mesh shaders are available and enabled on this device");

            let swapchain = instance
                .create_swapchain({
                    let mut desc = monarch_gpu::SwapchainCreateDesc::new(resource_manager.clone(), surface.clone());
                    desc.image_count = 4;
                    desc.extent = monarch_gpu::Extent2D {
                        width: 720,
                        height: 480,
                    };
                    desc
                })
                .expect("Failed to create swapchain");

            let shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc {
                    debug_name: Some("triangle_mesh".to_string()),
                    pipeline_type: monarch_gpu::PipelineType::Mesh,
                    stages: &[
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Mesh,
                            byte_code: include_bytes!("shaders/bin/triangle_mesh.mesh.spv"),
                            entry_point: "main".to_string(),
                        },
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Fragment,
                            byte_code: include_bytes!("shaders/bin/triangle_mesh.frag.spv"),
                            entry_point: "main".to_string(),
                        },
                    ],
                    graphics_state: Some(monarch_gpu::GraphicsStateDesc {
                        color_formats: &[swapchain.image_format()],
                        ..Default::default()
                    }),
                })
                .expect("Failed to create mesh shader");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                dispatcher,
                _window: window,
            });
        }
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
            },
            WindowEvent::RedrawRequested => {
                if self.frame % 60 == 0 {
                    info!("Frame: {}", self.frame);
                }

                self.frame += 1;
                let state = self.state.as_mut().unwrap();
                let mut command_buffer = state
                    .dispatcher
                    .begin_command_buffer()
                    .expect("Failed to begin command buffer");

                let swapchain_image = command_buffer
                    .bind_swapchain(&state.swapchain)
                    .expect("Failed to bind swapchain image");

                let mut pass_renderer = command_buffer
                    .begin_rendering(monarch_gpu::PassRendererDesc {
                        draw_area: monarch_gpu::DrawArea {
                            draw_count: 1,
                            ..Default::default()
                        },
                        color_attachments: &[monarch_gpu::ColorTarget {
                            texture: swapchain_image,
                            ..Default::default()
                        }],
                        ..Default::default()
                    })
                    .expect("Failed to begin rendering");

                // Draw using mesh shader - one workgroup generates one triangle
                pass_renderer
                    .draw_mesh(&monarch_gpu::MeshDrawDesc {
                        shader: state.shader,
                        push_data: None,
                        workgroups: [1, 1, 1], // One workgroup generates our triangle
                    })
                    .expect("Failed to draw with mesh shader");

                drop(pass_renderer);
                command_buffer.end_rendering().expect("Failed to end rendering");
                state
                    .dispatcher
                    .submit_command_buffer(command_buffer)
                    .expect("Failed to submit command buffer");
            },
            _ => (),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder().filter_level(LevelFilter::Debug).try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App::<monarch_gpu::VulkanApi> { state: None, frame: 0 };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
