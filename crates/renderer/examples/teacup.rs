//! Teacup glTF model loading example.
//!
//! Demonstrates loading a glTF model and rendering it with the Camera,
//! Material, and DrawCommand systems.

use glam::{Mat4, Vec3};
use log::{debug, info, LevelFilter};
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use monarch_gpu::{traits::ResourceManager, Handle, VulkanApi};
use monarch_renderer::{
    mesh::{Mesh, MeshDesc, MeshIndices, VertexFormat},
    Camera, DefaultRenderer, DirectionalLightDesc, DrawCommand, Extent2D, LightingDesc, Material,
    MaterialDesc, MaterialInput, Renderer, RendererDesc, StandardMaterialDesc, SwapchainPassDesc,
};

/// Vertex format for the teacup mesh.
/// Matches the standard material vertex layout (position, normal, uv).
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

        // Initialize renderer
        let mut renderer = DefaultRenderer::<VulkanApi>::new(
            RendererDesc::new(&window, Extent2D { width: 720, height: 480 })
                .application_name(title),
        )
        .expect("Failed to create renderer");

        // Create camera with perspective projection
        let eye = Vec3::new(0.0, -0.05, 0.2);
        let target = Vec3::new(0.0, 0.05, 0.0);
        let camera = Camera::perspective(45.0_f32.to_radians(), 720.0 / 480.0, 0.01, 100.0)
            .with_view(Mat4::look_at_rh(eye, target, Vec3::Y))
            .with_position(eye);

        // Create PBR material (warm ceramic)
        let material = renderer
            .create_material(&MaterialDesc::Standard(StandardMaterialDesc {
                base_color: MaterialInput::Value([0.9, 0.85, 0.8, 1.0]),
                metallic: MaterialInput::Value(0.9),
                roughness: MaterialInput::Value(0.8),
                reflectance: MaterialInput::Value(0.6),
                ..Default::default()
            }))
            .expect("Failed to create material");

        // Load the teacup model
        let asset_path = format!("{}/examples/assets/teacup.glb", env!("CARGO_MANIFEST_DIR"));
        let mesh_data = load_gltf(&asset_path);

        // Create mesh from vertex/index data
        let mesh = renderer
            .create_mesh(
                MeshDesc::default()
                    .debug_name("teacup")
                    .vertices(&mesh_data.vertices)
                    .indices(Some(MeshIndices::U32(&mesh_data.indices))),
            )
            .expect("Failed to create mesh");

        // Create depth buffer
        let depth_texture = renderer
            .resource_manager_mut()
            .create_texture(
                &monarch_gpu::TextureDesc::default()
                    .debug_name("depth buffer")
                    .format(monarch_gpu::ImageFormat::D32Float)
                    .usage(monarch_gpu::ImageUsage::DepthStencil)
                    .dimensions([720, 480, 1])
                    .mip_levels(1),
            )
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
                if self.frame.is_multiple_of(60) {
                    info!("Frame: {}", self.frame);
                }

                self.frame += 1;
                let state = self.state.as_mut().unwrap();

                // Calculate model transform with rotation
                let time = self.frame as f32 * 0.016;
                let model_transform = Mat4::from_translation(Vec3::new(0.0, 0.1, 0.0))
                    * Mat4::from_rotation_y(time * 0.5)
                    * Mat4::from_rotation_x(std::f32::consts::PI);

                // Begin frame
                let frame = state
                    .renderer
                    .begin_frame()
                    .expect("Failed to begin frame");

                // Set up lighting - directional light from upper right
                let sun = DirectionalLightDesc::default()
                    .direction([1.0, 1.0, 1.0])
                    .intensity(1.0);
                frame
                    .set_lighting(&LightingDesc::new(&[sun.into()]))
                    .expect("Failed to set lighting");

                // Begin render pass with camera and depth testing
                {
                    let pass = frame
                        .begin_swapchain_pass(
                            SwapchainPassDesc::new(&state.camera)
                                .depth_texture(Some(state.depth_texture)),
                        )
                        .expect("Failed to begin render pass");

                    pass.draw(&DrawCommand::new(
                        &state.mesh,
                        &state.material,
                        model_transform,
                    ))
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
