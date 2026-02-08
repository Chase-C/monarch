//! Triangle with vertex buffer example using monarch-renderer.
//!
//! This example demonstrates the Mesh abstraction provided by monarch-renderer.
//! Vertices are defined using `#[derive(VertexFormat)]` and uploaded via
//! `renderer.create_mesh()`, which handles buffer creation automatically.
//!
//! Note: In the bindless architecture, vertex data is read from storage buffers
//! in the shader rather than via vertex input bindings.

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
use monarch_rendering::{
    mesh::{Mesh, MeshDesc, VertexFormat},
    DefaultRenderer, Material, Renderer, RendererDesc, SwapchainPassDesc,
};

#[derive(VertexFormat, Clone, Debug, Copy)]
#[repr(C)]
struct Vertex {
    #[vertex(location = 0)]
    pos: [f32; 4],
    #[vertex(location = 1)]
    color: [f32; 4],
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

struct AppState {
    renderer: DefaultRenderer<VulkanApi>,
    material: Material,
    mesh: Mesh<Vertex>,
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

        let title = "Monarch Render Triangle Vertices Example";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
            .with_resizable(false);

        let window = event_loop.create_window(window_attrs).unwrap();

        // Initialize GPU resources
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

        let mut renderer = DefaultRenderer::<VulkanApi>::new(RendererDesc {
            resource_manager: resource_manager.clone(),
            swapchain,
            dispatcher,
        });

        // Get swapchain format
        let swapchain_format = renderer.swapchain_format();

        // Create shader pipeline
        let shader = resource_manager
            .create_shader(&monarch_gpu::ShaderDesc {
                debug_name: Some("triangle_vertices".to_string()),
                pipeline_type: monarch_gpu::PipelineType::Graphics,
                stages: &[
                    monarch_gpu::ShaderEntry {
                        stage: monarch_gpu::ShaderStage::Vertex,
                        byte_code: include_bytes!(
                            "../../gpu/examples/shaders/bin/triangle_vertices.vert.spv"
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

        // Create mesh from vertex data
        let mesh = renderer
            .create_mesh(MeshDesc {
                debug_name: Some("triangle"),
                vertices: &VERTICES,
                ..Default::default()
            })
            .expect("Failed to create mesh");

        let material = Material::from_pipeline(shader);

        self.state = Some(AppState {
            renderer,
            material,
            mesh,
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

                    // In bindless mode, we pass vertex buffer info via push constants.
                    // For this simple example, we just issue a basic draw.
                    pass.draw(&DrawDesc {
                        shader: state.material.pipeline(),
                        index_count: state.mesh.vertex_count,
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
