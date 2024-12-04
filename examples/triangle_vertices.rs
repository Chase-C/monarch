use log::{ debug, info, LevelFilter };

use monarch::traits::*;

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ EventLoop, ControlFlow },
    window::Window,
};

#[derive(Clone, Debug, Copy)]
struct Vertex {
    pos:   [ f32; 4 ],
    color: [ f32; 4 ],
}

const VERTICES: [ Vertex; 3 ] = [
    Vertex {
        pos:   [ -1.0, 1.0, 0.0, 1.0 ],
        color: [  0.0, 1.0, 0.0, 1.0 ],
    },
    Vertex {
        pos:   [ 1.0, 1.0, 0.0, 1.0 ],
        color: [ 0.0, 0.0, 1.0, 1.0 ],
    },
    Vertex {
        pos:   [ 0.0, -1.0, 0.0, 1.0 ],
        color: [ 1.0,  0.0, 0.0, 1.0 ],
    },
];

struct AppState<A: monarch::Api> {
    pub swapchain:         A::Swapchain,
    pub dispatcher:        monarch::Dispatcher<A::Dispatcher, (monarch::Graphics, (), (), monarch::Present)>,
    pub shader:            monarch::Handle<monarch::Shader>,
    pub vertex_buffer:     monarch::Handle<monarch::Buffer>,
    pub _resource_manager: A::ResourceManager,
    pub _window:           winit::window::Window,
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

            let mut device = renderer.create_device(device_id.unwrap(), (
                monarch::DispatcherDesc::<(monarch::Graphics, monarch::Present)>::new(),
            )).expect("Failed to create device");

            let (mut resource_manager, dispatchers) = device.device_resources().expect("Failed to get device resources");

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
                vertex_shader:   monarch::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle_vertices.vert.spv").to_vec(), entry_point: "main".to_string() },
                fragment_shader: monarch::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.frag.spv").to_vec(),          entry_point: "main".to_string() },
                bind_groups:     Vec::new(),
                graphics_state:  monarch::GraphicsStateDesc {
                    color_formats: vec![ swapchain.image_format() ],
                    buffer_bindings: vec![
                        monarch::BufferBinding {
                            stride:     std::mem::size_of::<Vertex>() as _,
                            input_rate: monarch::InputRate::Vertex,
                            attributes: vec![
                                monarch::BufferAttributes { offset: offset_of!(Vertex, pos)   as u32, format: monarch::ImageFormat::R32G32B32A32Float },
                                monarch::BufferAttributes { offset: offset_of!(Vertex, color) as u32, format: monarch::ImageFormat::R32G32B32A32Float },
                            ],
                        },
                    ],
                    ..Default::default()
                },
            }).expect("Failed to create shader");

            let vertex_buffer = resource_manager.create_buffer(&monarch::BufferDesc {
                debug_name: Some("triangle vertex buffer".to_string()),
                size:       3 * std::mem::size_of::<Vertex>(),
                usage:      monarch::BufferUsage::Vertex,
                location:   monarch::MemoryLocation::CpuToGpu,
            }).expect("Failed to create buffer");

            resource_manager
                .copy_slice_to_buffer(vertex_buffer, &VERTICES)
                .expect("Failed to copy slice to buffer");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                vertex_buffer,
                dispatcher:        dispatchers.0,
                _resource_manager: resource_manager,
                _window:           window,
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

                pass_renderer.draw(&monarch::DrawDesc {
                    shader: state.shader,
                    triangles: 1,
                    vertex_buffer: Some(state.vertex_buffer),
                    ..Default::default()
                }).expect("Failed to draw");

                frame.end_rendering(pass_renderer).expect("Failed to end rendering");
                frame.submit().expect("Failed to submit frame");
            }
            _ => (),
        }
    }
}

// Simple offset_of macro akin to C++ offsetof
#[macro_export]
macro_rules! offset_of {
    ($base:path, $field:ident) => {{
        #[allow(unused_unsafe)]
        unsafe {
            let b: $base = std::mem::zeroed();
            (&b.$field as *const _ as isize) - (&b as *const _ as isize)
        }
    }};
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder().filter_level(LevelFilter::Debug).try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App::<monarch::VulkanApi> { state: None, frame: 0 };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
