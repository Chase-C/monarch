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
    pub compute_shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub graphics_shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub vertex_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub bind_group: monarch_gpu::Handle<monarch_gpu::BindGroup>,
    pub _window: winit::window::Window,
    pub vertices_generated: bool,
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
            let title = "Monarch GPU Triangle Compute Example";
            let window_attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
                .with_resizable(false);

            let window = event_loop.create_window(window_attrs).unwrap();
            let renderer = A::initialize(monarch_gpu::RendererCreateDesc {
                application_name: title,
                application_version: 1,
                raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
                enable_validation: true,
            })
            .expect("Failed to initialize Vulkan renderer");

            let surface = renderer.create_surface(&window).expect("Failed to create surface");
            let device_details = renderer
                .enumerate_devices(Some(&surface))
                .expect("Failed to enumerate devices");
            let device_id = device_details.iter().next().map(|details| details.device_id);

            let monarch_gpu::DeviceResources {
                mut resource_manager,
                dispatchers,
            } = renderer
                .create_device(monarch_gpu::DeviceCreateDesc {
                    device_id: device_id.unwrap(),
                    dispatcher_descs: vec![monarch_gpu::DispatcherDesc {
                        capabilities: monarch_gpu::DispatchCapabilities::Graphics
                            | monarch_gpu::DispatchCapabilities::Present
                            | monarch_gpu::DispatchCapabilities::Compute,
                        priority: monarch_gpu::Priority::Medium,
                    }],
                    optional_extensions: monarch_gpu::OptionalExtensions::default(),
                })
                .expect("Failed to create device");

            let dispatcher = dispatchers.into_iter().next().unwrap();

            let swapchain = renderer
                .create_swapchain(monarch_gpu::SwapchainCreateDesc {
                    resource_manager: resource_manager.clone(),
                    surface: surface.clone(),
                    format: monarch_gpu::ImageFormat::B8G8R8A8SRGB,
                    usage: monarch_gpu::ImageUsage::Color,
                    present_mode: monarch_gpu::PresentMode::Fifo,
                    image_count: 4,
                    extent: monarch_gpu::Extent2D {
                        width: 720,
                        height: 480,
                    },
                    old_swapchain: None,
                })
                .expect("Failed to create swapchain");

            // Create vertex buffer for 3 vertices
            // Each vertex has: vec2 position + vec3 color + float padding = 6 floats = 24 bytes
            let vertex_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("compute_triangle_vertices".to_string()),
                    size: 3 * 6 * std::mem::size_of::<f32>(), // 3 vertices * 6 floats * 4 bytes
                    usage: monarch_gpu::BufferUsage::Storage | monarch_gpu::BufferUsage::Vertex,
                    location: monarch_gpu::MemoryLocation::GpuOnly,
                })
                .expect("Failed to create vertex buffer");

            // Create bind group layout for the vertex buffer (used in both compute and vertex shaders)
            let bind_group_layout = resource_manager
                .create_bind_group_layout(&monarch_gpu::BindGroupLayoutDesc {
                    bindings: vec![monarch_gpu::BindingLayout {
                        binding_type: monarch_gpu::BindingType::StorageBuffer,
                        count: 1,
                        shader_stage: monarch_gpu::ShaderStage::Compute | monarch_gpu::ShaderStage::Vertex,
                    }],
                    variable_binding: None,
                })
                .expect("Failed to create bind group layout");

            info!("Created bind group layout");

            // Create bind group
            let bind_group = resource_manager
                .create_bind_group(&monarch_gpu::BindGroupDesc {
                    layout: bind_group_layout,
                    bindings: vec![monarch_gpu::Binding::StorageBuffer(vertex_buffer)],
                })
                .expect("Failed to create bind group");

            info!("Created bind group");

            // Create compute shader for vertex generation
            let compute_shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc::Compute {
                    debug_name: Some("triangle_gen".to_string()),
                    compute_shader: monarch_gpu::ShaderEntry {
                        byte_code: include_bytes!("shaders/bin/triangle_gen.comp.spv").to_vec(),
                        entry_point: "main".to_string(),
                    },
                    bind_groups: vec![bind_group_layout],
                })
                .expect("Failed to create compute shader");

            info!("Created compute shader");

            // Create graphics shader for rendering
            let graphics_shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc::Graphics {
                    debug_name: Some("triangle_compute".to_string()),
                    vertex_shader: monarch_gpu::ShaderEntry {
                        byte_code: include_bytes!("shaders/bin/triangle_compute.vert.spv").to_vec(),
                        entry_point: "main".to_string(),
                    },
                    fragment_shader: monarch_gpu::ShaderEntry {
                        byte_code: include_bytes!("shaders/bin/triangle.frag.spv").to_vec(),
                        entry_point: "main".to_string(),
                    },
                    bind_groups: vec![bind_group_layout],
                    graphics_state: monarch_gpu::GraphicsStateDesc {
                        color_formats: vec![swapchain.image_format()],
                        ..Default::default()
                    },
                })
                .expect("Failed to create graphics shader");

            info!("Created graphics shader");

            self.state = Some(AppState::<A> {
                swapchain,
                compute_shader,
                graphics_shader,
                vertex_buffer,
                bind_group,
                dispatcher,
                _window: window,
                vertices_generated: false,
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
                let frame = state
                    .dispatcher
                    .begin_frame(monarch_gpu::BeginFrameDesc {
                        swapchain: Some(state.swapchain.clone()),
                    })
                    .expect("Failed to begin frame");

                // Generate vertices with compute shader on first frame
                if !state.vertices_generated {
                    info!("Generating triangle vertices with compute shader...");

                    frame
                        .dispatch_compute(monarch_gpu::ComputeDispatchDesc {
                            shader: state.compute_shader,
                            workgroups: [3, 1, 1], // 3 workgroups for 3 vertices
                            bind_groups: vec![state.bind_group],
                        })
                        .expect("Failed to dispatch compute");

                    state.vertices_generated = true;
                    info!("Vertices generated!");
                }

                let frame_image = frame.swapchain_image();
                let pass_renderer = frame
                    .begin_rendering(monarch_gpu::PassRendererDesc {
                        draw_area: monarch_gpu::DrawArea {
                            draw_count: 1,
                            bounds: None,
                            viewport: None,
                            scissor: None,
                        },
                        color_attachments: vec![frame_image],
                        depth_stencil_attachment: None,
                    })
                    .expect("Failed to begin rendering");

                // Render the triangle using the compute-generated vertices
                pass_renderer
                    .draw(&monarch_gpu::DrawDesc::Graphics {
                        shader: state.graphics_shader,
                        triangles: 1,
                        vertex_offset: 0,
                        index_offset: 0,
                        vertex_buffer: Some(state.vertex_buffer),
                        index_buffer: None,
                        bind_groups: vec![state.bind_group],
                    })
                    .expect("Failed to draw");

                frame.end_rendering(pass_renderer).expect("Failed to end rendering");
                frame.submit().expect("Failed to submit frame");

                // Request next frame
                state._window.request_redraw();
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
