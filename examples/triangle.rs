use log::{ debug, info, LevelFilter };

use monarch::traits::*;

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ EventLoop, ControlFlow },
    window::Window,
};

struct AppState<A: monarch::Api> {
    pub swapchain:  A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub shader:     monarch::Handle<monarch::Shader>,
    pub _window:    winit::window::Window,
}

struct App<A: monarch::Api> {
    pub state: Option<AppState<A>>,
    pub frame: u32,
}

impl<A: monarch::Api> winit::application::ApplicationHandler for App<A> {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.state.is_none() {
            let title        = "Monarch Triangle Example";
            let window_attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
                .with_resizable(false);

            let window = event_loop.create_window(window_attrs).unwrap();

            let renderer = A::initialize(
                monarch::RendererCreateDesc {
                    application_name:    title,
                    application_version: 1,
                    raw_display_handle:  Some(window.display_handle().unwrap().as_raw()),
                    enable_validation:   true,
                },
            ).expect("Failed to initialize Vulkan renderer");

            let surface        = renderer.create_surface(&window).expect("Failed to create surface");
            let device_details = renderer.enumerate_devices(Some(&surface)).expect("Failed to enumerate devices");
            let device_id      = device_details.iter().next().map(|details| { details.device_id });

            let monarch::DeviceResources {
                mut resource_manager,
                dispatchers,
            } = renderer.create_device(device_id.unwrap(), [
                monarch::DispatcherDesc {
                    capabilities: monarch::DispatchCapabilities::Graphics,
                    priority:     monarch::Priority::High,
                },
            ]).expect("Failed to create device");

            let swapchain = renderer.create_swapchain(monarch::SwapchainCreateDesc {
                resource_manager: resource_manager.clone(),
                surface:          surface.clone(),
                format:           monarch::ImageFormat::B8G8R8A8SRGB,
                usage:            monarch::ImageUsage::Color,
                present_mode:     monarch::PresentMode::Fifo,
                image_count:      4,
                extent:           monarch::Extent2D { width: 720, height: 480 },
                old_swapchain:    None,
            }).expect("Failed to create swapchain");

            let shader = resource_manager.create_shader(&monarch::ShaderDesc {
                debug_name:      Some("triangle".to_string()),
                vertex_shader:   monarch::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.vert.spv").to_vec(), entry_point: "main".to_string() },
                fragment_shader: monarch::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.frag.spv").to_vec(), entry_point: "main".to_string() },
                bind_groups:     Vec::new(),
                graphics_state:  monarch::GraphicsStateDesc {
                    color_formats: vec![ swapchain.image_format() ],
                    ..Default::default()
                },
            }).expect("Failed to create shader");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                dispatcher: dispatchers[0].clone(),
                _window:    window,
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
                let frame = state.dispatcher
                    .begin_frame(monarch::BeginFrameDesc { swapchain: Some(state.swapchain.clone()) })
                    .expect("Failed to begin frame");

                let frame_image   = frame.swapchain_image();
                let pass_renderer = frame.begin_rendering(monarch::PassRendererDesc {
                    color_attachments: vec![ frame_image ],
                    ..Default::default()
                }).expect("Failed to begin rendering");

                pass_renderer.draw(&monarch::DrawDesc { shader: state.shader, triangles: 1, ..Default::default() }).expect("Failed to draw");

                frame.end_rendering(pass_renderer).expect("Failed to end rendering");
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
    let mut app = App::<monarch::VulkanApi> { state: None, frame: 0 };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
