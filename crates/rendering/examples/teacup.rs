//! Teacup example — showcases monarch-rendering utilities with monarch-gpu.
//!
//! Loads a glTF teacup model and renders it with physically-based lighting
//! using Camera, Mesh, Material, and Light utilities from monarch-rendering
//! combined directly with the monarch-gpu rendering API.

use glam::{Mat4, Vec3};
use log::{debug, info, LevelFilter};
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use monarch_gpu::{
    self as gpu,
    traits::{Api, CommandBuffer, Dispatcher, Instance, PassRenderer, ResourceManager, Swapchain},
    types::PushData,
    VulkanApi,
};
use monarch_rendering::{
    light::{AmbientLightDesc, DirectionalLightDesc, LightDesc, LightingDesc},
    mesh::{MeshDesc, MeshIndices, MeshInstance, VertexFormat},
    Camera, Material,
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

/// Push constants matching the teacup.slang shader layout.
#[repr(C)]
#[derive(Clone, Copy)]
struct PushConstants {
    vertex_buffer_ptr: u64,
    camera_ptr: u64,
    model_ptr: u64,
    lights_ptr: u64,
    base_color: [f32; 4],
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

#[allow(dead_code)]
struct AppState {
    resource_manager: <VulkanApi as gpu::Api>::ResourceManager,
    swapchain: <VulkanApi as gpu::Api>::Swapchain,
    dispatcher: <VulkanApi as gpu::Api>::Dispatcher,
    material: Material,
    instance: MeshInstance<Vertex>,
    camera: Camera,
    depth_texture: gpu::Handle<gpu::Texture>,
    camera_buffer: gpu::Handle<gpu::Buffer>,
    model_buffer: gpu::Handle<gpu::Buffer>,
    light_buffer: gpu::Handle<gpu::Buffer>,
    camera_gpu_ptr: u64,
    model_gpu_ptr: u64,
    light_gpu_ptr: u64,
    vertex_gpu_ptr: u64,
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

        // Initialize GPU via monarch-gpu directly
        let instance = VulkanApi::initialize(gpu::InstanceCreateDesc {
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
            .create_device(gpu::DeviceCreateDesc {
                device_id: device_details.device_id,
                dispatcher_descs: &[gpu::DispatcherDesc {
                    capabilities: gpu::DispatchCapabilities::Graphics
                        | gpu::DispatchCapabilities::Present
                        | gpu::DispatchCapabilities::Transfer,
                    priority: gpu::Priority::High,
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
            .create_swapchain(gpu::SwapchainCreateDesc::new(
                resource_manager.clone(),
                surface,
            ))
            .expect("Failed to create swapchain");

        let swapchain_format = swapchain.image_format();

        // Create camera
        let eye = Vec3::new(0.0, -0.05, 0.2);
        let target = Vec3::new(0.0, 0.05, 0.0);
        let camera = Camera::perspective(45.0_f32.to_radians(), 720.0 / 480.0, 0.01, 100.0)
            .with_view(Mat4::look_at_rh(eye, target, Vec3::Y))
            .with_position(eye);

        // Set up lighting
        let sun = DirectionalLightDesc {
            direction: [0.5, 1.0, 0.3],
            intensity: 1.0,
            ..Default::default()
        };
        let lights = [LightDesc::from(sun)];
        let lighting = LightingDesc::new(&lights).ambient(AmbientLightDesc {
            color: [1.0, 1.0, 1.0],
            intensity: 0.15,
        });

        // Create GPU buffers for camera, lights, and model
        let (camera_buffer, camera_gpu_ptr) = camera
            .create_buffer(&mut resource_manager)
            .expect("Failed to create camera buffer");
        let (light_buffer, light_gpu_ptr) = lighting
            .create_buffer(&mut resource_manager)
            .expect("Failed to create light buffer");

        // Create shader pipeline
        let shader = resource_manager
            .create_shader(&gpu::ShaderDesc {
                debug_name: Some("teacup".to_string()),
                pipeline_type: gpu::PipelineType::Graphics,
                stages: &[
                    gpu::ShaderEntry {
                        stage: gpu::ShaderStage::Vertex,
                        byte_code: include_bytes!("shaders/bin/teacup.vert.spv"),
                        ..Default::default()
                    },
                    gpu::ShaderEntry {
                        stage: gpu::ShaderStage::Fragment,
                        byte_code: include_bytes!("shaders/bin/teacup.frag.spv"),
                        ..Default::default()
                    },
                ],
                graphics_state: Some(gpu::GraphicsStateDesc {
                    color_formats: &[swapchain_format],
                    depth_stencil_format: Some(gpu::ImageFormat::D32Float),
                    depth_test: Some(gpu::DepthTest::default()),
                    ..Default::default()
                }),
            })
            .expect("Failed to create shader");

        let material = Material::from_pipeline(shader);

        // Load the teacup model
        let asset_path = format!("{}/examples/assets/teacup.glb", env!("CARGO_MANIFEST_DIR"));
        let mesh_data = load_gltf(&asset_path);

        // Build mesh via MeshDesc::build() and wrap in MeshInstance
        let mesh = MeshDesc {
            debug_name: Some("teacup"),
            vertices: &mesh_data.vertices,
            indices: Some(MeshIndices::U32(&mesh_data.indices)),
            ..Default::default()
        }
        .build(&mut resource_manager)
        .expect("Failed to create mesh");

        let instance = MeshInstance::new(mesh);
        let (model_buffer, model_gpu_ptr) = instance
            .create_model_buffer(&mut resource_manager)
            .expect("Failed to create model buffer");
        let vertex_gpu_ptr = instance
            .vertex_gpu_ptr(&mut resource_manager)
            .expect("Failed to get vertex buffer GPU ptr");

        // Create depth buffer
        let depth_texture = resource_manager
            .create_texture(&gpu::TextureDesc {
                debug_name: Some("depth buffer".to_string()),
                format: gpu::ImageFormat::D32Float,
                usage: gpu::ImageUsage::DepthStencilAttachment,
                dimensions: [720, 480, 1],
                mip_levels: 1,
                ..Default::default()
            })
            .expect("Failed to create depth texture");

        self.state = Some(AppState {
            resource_manager,
            swapchain,
            dispatcher,
            material,
            instance,
            camera,
            depth_texture,
            camera_buffer,
            model_buffer,
            light_buffer,
            camera_gpu_ptr,
            model_gpu_ptr,
            light_gpu_ptr,
            vertex_gpu_ptr,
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

                // Begin command buffer and bind swapchain
                let mut cmd = state
                    .dispatcher
                    .begin_command_buffer()
                    .expect("Failed to begin command buffer");

                let swapchain_image = cmd
                    .bind_swapchain(&state.swapchain)
                    .expect("Failed to bind swapchain");

                // Begin render pass
                let pass = cmd
                    .begin_rendering(gpu::PassRendererDesc {
                        draw_area: gpu::DrawArea {
                            draw_count: 1,
                            ..Default::default()
                        },
                        color_attachments: &[swapchain_image],
                        depth_stencil_attachment: Some(state.depth_texture),
                    })
                    .expect("Failed to begin rendering");

                // Build push constants with GPU pointers
                let push_constants = PushConstants {
                    vertex_buffer_ptr: state.vertex_gpu_ptr,
                    camera_ptr: state.camera_gpu_ptr,
                    model_ptr: state.model_gpu_ptr,
                    lights_ptr: state.light_gpu_ptr,
                    base_color: [0.8, 0.6, 0.4, 1.0], // Warm ceramic color
                };

                let mesh = &state.instance.mesh;
                let index_count = mesh
                    .indices
                    .as_ref()
                    .map(|i| i.count)
                    .unwrap_or(mesh.vertex_count);

                pass.draw(&gpu::DrawDesc {
                    shader: state.material.pipeline(),
                    push_data: Some(PushData::from(&push_constants)),
                    index_buffer: mesh.indices.as_ref().map(|i| i.buffer),
                    index_count,
                    ..Default::default()
                })
                .expect("Failed to draw");

                cmd.end_rendering(pass).expect("Failed to end rendering");

                state
                    .dispatcher
                    .submit_command_buffer(cmd)
                    .expect("Failed to submit command buffer");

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
