use log::{LevelFilter, debug, info};

use monarch_gpu::traits::*;

use raw_window_handle::HasDisplayHandle;
use smallvec::SmallVec;
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

#[derive(Clone, Debug, Copy)]
struct Vertex {
    pub pos: [f32; 4],
    pub color: [f32; 4],
}

const VERTICES: [Vertex; 3] = [
    Vertex {
        pos: [-0.5, 0.5, 0.0, 1.0],
        color: [0.0, 1.0, 0.0, 1.0],
    },
    Vertex {
        pos: [0.5, 0.5, 0.0, 1.0],
        color: [0.0, 0.0, 1.0, 1.0],
    },
    Vertex {
        pos: [0.0, -0.5, 0.0, 1.0],
        color: [1.0, 0.0, 0.0, 1.0],
    },
];

struct AppState<A: monarch_gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub vertex_gpu_ptr: u64,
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
            let title = "Monarch GPU Triangle Vertices Example";
            let window_attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
                .with_resizable(false);

            let window = event_loop.create_window(window_attrs).unwrap();
            let renderer = A::initialize(monarch_gpu::InstanceCreateDesc {
                application_name: title,
                application_version: 1,
                raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
                ..Default::default()
            })
            .expect("Failed to initialize Vulkan renderer");

            let surface = renderer.create_surface(&window).expect("Failed to create surface");
            let device_details = renderer
                .enumerate_devices(Some(&surface))
                .expect("Failed to enumerate devices");
            let selected = device_details.first().expect("No suitable device");

            let monarch_gpu::DeviceResources {
                mut resource_manager,
                dispatchers,
                ..
            } = renderer
                .create_device(monarch_gpu::DeviceCreateDesc {
                    device_id: selected.device_id,
                    dispatcher_descs: &[monarch_gpu::DispatcherDesc {
                        capabilities: monarch_gpu::DispatchCapabilities::Graphics
                            | monarch_gpu::DispatchCapabilities::Present,
                        priority: monarch_gpu::Priority::Medium,
                    }],
                    queue_families: Some(&selected.queue_families),
                    extensions: monarch_gpu::DeviceExtensions::default(),
                })
                .expect("Failed to create device");

            let dispatcher = dispatchers.into_iter().next().unwrap();

            let swapchain = renderer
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
                    debug_name: Some("triangle".to_string()),
                    pipeline_type: monarch_gpu::PipelineType::Graphics,
                    stages: &[
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Vertex,
                            byte_code: include_bytes!("shaders/bin/triangle_vertices.vert.spv"),
                            entry_point: "main".to_string(),
                        },
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Fragment,
                            byte_code: include_bytes!("shaders/bin/triangle.frag.spv"),
                            entry_point: "main".to_string(),
                        },
                    ],
                    graphics_state: Some(monarch_gpu::GraphicsStateDesc {
                        color_formats: &[swapchain.image_format()],
                        ..Default::default()
                    }),
                })
                .expect("Failed to create shader");

            let vertex_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("triangle vertex buffer".to_string()),
                    size: 3 * std::mem::size_of::<Vertex>(),
                    usage: monarch_gpu::BufferUsage::Storage,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::types::SliceToBufferCopyDesc {
                    slice: &VERTICES,
                    buffer: vertex_buffer,
                    offset: 0,
                })
                .expect("Failed to copy slice to buffer");

            let vertex_gpu_ptr = resource_manager
                .buffer_gpu_ptr(vertex_buffer)
                .expect("Failed to get vertex buffer GPU pointer");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                vertex_gpu_ptr,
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

                let push_data = monarch_gpu::types::PushData {
                    bytes: SmallVec::from_slice(&state.vertex_gpu_ptr.to_ne_bytes()),
                };

                pass_renderer
                    .draw(&monarch_gpu::DrawDesc {
                        shader: state.shader,
                        push_data: Some(push_data),
                        index_count: 3,
                        ..Default::default()
                    })
                    .expect("Failed to draw");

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
    let mut app = App::<monarch_gpu::VulkanApi> { state: None, frame: 0 };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
