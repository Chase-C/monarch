//! Teacup glTF model loading example.
//!
//! Demonstrates loading a glTF model and rendering it with the bindless
//! renderer. Camera, lighting, and material data are passed via push constants.

use glam::{Mat4, Vec3};
use log::{debug, info, LevelFilter};
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use monarch_gpu::{
    traits::{Instance, ResourceManager},
    types::commands::DrawDesc,
    Handle, VulkanApi,
};
use monarch_rendering::{
    mesh::{Mesh, MeshDesc, MeshIndices, VertexFormat},
    Camera, DefaultRenderer, Material, Renderer, RendererDesc, SwapchainPassDesc,
};

/// Vertex format for the teacup mesh.
#[derive(VertexFormat, Clone, Copy, Debug)]
#[repr(C)]
struct Vertex {
    #[vertex(location = 0)]
    position: [f32; 3],
    #[vertex(location = 1)]
    normal: [f32; 3],
    #[vertex(location = 2)]
    uv: [f32; 2],
}

/// Loaded mesh data from glTF.
struct MeshData {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

/// Load a glTF mesh from file.
fn load_gltf(path: &str) -> MeshData {
    let (document, buffers, _images) = gltf::import(path).expect("Failed to load glTF");

    let mesh = document.meshes().next().expect("No meshes in glTF");
    let primitive = mesh.primitives().next().expect("No primitives in mesh");

    let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));

    let positions: Vec<[f32; 3]> = reader
        .read_positions()
        .expect("No positions in mesh")
        .collect();

    let normals: Vec<[f32; 3]> = reader
        .read_normals()
        .expect("No normals in mesh")
        .collect();

    // UVs are optional - use zeros if not present
    let uvs: Vec<[f32; 2]> = reader
        .read_tex_coords(0)
        .map(|iter| iter.into_f32().collect())
        .unwrap_or_else(|| vec![[0.0, 0.0]; positions.len()]);

    let indices: Vec<u32> = reader
        .read_indices()
        .expect("No indices in mesh")
        .into_u32()
        .collect();

    let vertices = positions
        .iter()
        .zip(normals.iter())
        .zip(uvs.iter())
        .map(|((p, n), uv)| Vertex {
            position: *p,
            normal: *n,
            uv: *uv,
        })
        .collect();

    info!(
        "Loaded mesh: {} vertices, {} indices",
        positions.len(),
        indices.len()
    );

    MeshData { vertices, indices }
}

struct AppState {
    renderer: DefaultRenderer<VulkanApi>,
    material: Material,
    mesh: Mesh<Vertex>,
    camera: Camera,
    depth_texture: Handle<monarch_gpu::Texture>,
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

        let title = "Monarch Teacup Example";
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

        // Create camera with perspective projection
        let eye = Vec3::new(0.0, -0.05, 0.2);
        let target = Vec3::new(0.0, 0.05, 0.0);
        let camera = Camera::perspective(45.0_f32.to_radians(), 720.0 / 480.0, 0.01, 100.0)
            .with_view(Mat4::look_at_rh(eye, target, Vec3::Y))
            .with_position(eye);

        // Get swapchain format
        let swapchain_format = renderer.swapchain_format();

        // Create a simple shader pipeline for the teacup
        let shader = resource_manager
            .create_shader(&monarch_gpu::ShaderDesc {
                debug_name: Some("teacup".to_string()),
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
                    depth_stencil_format: Some(monarch_gpu::ImageFormat::D32Float),
                    depth_test: Some(monarch_gpu::types::shaders::DepthTest::default()),
                    ..Default::default()
                }),
            })
            .expect("Failed to create shader");

        let material = Material::from_pipeline(shader);

        // Load the teacup model
        let asset_path = format!("{}/examples/assets/teacup.glb", env!("CARGO_MANIFEST_DIR"));
        let mesh_data = load_gltf(&asset_path);

        // Create mesh from vertex/index data
        let mesh = renderer
            .create_mesh(MeshDesc {
                debug_name: Some("teacup"),
                vertices: &mesh_data.vertices,
                indices: Some(MeshIndices::U32(&mesh_data.indices)),
                ..Default::default()
            })
            .expect("Failed to create mesh");

        // Create depth buffer
        let depth_texture = resource_manager
            .create_texture(&monarch_gpu::TextureDesc {
                debug_name: Some("depth buffer".to_string()),
                format: monarch_gpu::ImageFormat::D32Float,
                usage: monarch_gpu::ImageUsage::DepthStencilAttachment,
                dimensions: [720, 480, 1],
                mip_levels: 1,
                ..Default::default()
            })
            .expect("Failed to create depth texture");

        self.state = Some(AppState {
            renderer,
            material,
            mesh,
            camera,
            depth_texture,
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

                // Begin render pass with depth testing
                {
                    let pass = frame
                        .begin_swapchain_pass(SwapchainPassDesc {
                            depth_texture: Some(state.depth_texture),
                            ..Default::default()
                        })
                        .expect("Failed to begin render pass");

                    // Draw the teacup mesh
                    let index_count = state
                        .mesh
                        .indices
                        .as_ref()
                        .map(|i| i.count)
                        .unwrap_or(state.mesh.vertex_count);

                    pass.draw(&DrawDesc {
                        shader: state.material.pipeline(),
                        index_buffer: state.mesh.indices.as_ref().map(|i| i.buffer),
                        index_count,
                        ..Default::default()
                    })
                    .expect("Failed to draw");
                }

                // Submit frame
                frame.submit().expect("Failed to submit frame");

                state._window.request_redraw();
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
