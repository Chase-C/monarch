//! Sponza scene prototype - a sandbox for testing the monarch rendering stack.

mod camera;
mod input;
mod scene;

use std::time::Instant;

use log::{LevelFilter, info};
use raw_window_handle::HasDisplayHandle;
use smallvec::SmallVec;
use winit::{
    event::{DeviceEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::{CursorGrabMode, Window},
};

use monarch_gpu as gpu;
use monarch_gpu::traits::*;
use monarch_gpu::types::PushData;

use camera::FlyCamera;
use input::InputState;
use scene::Scene;

const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

/// Push constants matching the shader (std430 layout).
#[repr(C)]
#[derive(Clone, Copy)]
struct PushConstants {
    vertex_buffer_ptr: u64,
    mvp_buffer_ptr: u64,
    texture_index: u32,
    sampler_index: u32,
    _padding: [u32; 2],           // align base_color_factor to offset 32 (std430 float4 alignment)
    base_color_factor: [f32; 4],  // offset 32
    alpha_cutoff: f32,            // offset 48
}

/// MVP buffer matching the shader.
#[repr(C)]
#[derive(Clone, Copy)]
struct MvpBuffer {
    model: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 3],
    _pad: f32,
}

struct AppState<A: gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub resource_manager: A::ResourceManager,
    pub shader: gpu::Handle<gpu::Shader>,
    pub depth_texture: gpu::Handle<gpu::Texture>,
    pub mvp_buffer: gpu::Handle<gpu::Buffer>,
    pub mvp_gpu_ptr: u64,
    pub scene: Scene,
    #[allow(dead_code)]
    pub default_texture: gpu::Handle<gpu::Texture>,
    pub default_texture_index: u32,
    pub fly_camera: FlyCamera,
    pub input: InputState,
    pub last_frame_time: Instant,
    pub window: Window,
}

struct App<A: gpu::Api> {
    pub state: Option<AppState<A>>,
    pub frame: u32,
}

impl<A: gpu::Api> winit::application::ApplicationHandler for App<A> {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let title = "SPONZA";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(
                WINDOW_WIDTH as f64,
                WINDOW_HEIGHT as f64,
            ))
            .with_resizable(true);

        let window = event_loop.create_window(window_attrs).unwrap();

        let instance = A::initialize(gpu::InstanceCreateDesc {
            application_name: title,
            application_version: 1,
            raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
            ..Default::default()
        })
        .expect("Failed to initialize Vulkan instance");

        let surface = instance
            .create_surface(&window)
            .expect("Failed to create surface");
        let device_details = instance
            .enumerate_devices(Some(&surface))
            .expect("Failed to enumerate devices");
        let device_id = device_details.iter().next().map(|d| d.device_id);

        let gpu::DeviceResources {
            mut resource_manager,
            dispatchers,
        } = instance
            .create_device(gpu::DeviceCreateDesc {
                device_id: device_id.unwrap(),
                dispatcher_descs: &[gpu::DispatcherDesc {
                    capabilities: gpu::DispatchCapabilities::Graphics
                        | gpu::DispatchCapabilities::Present
                        | gpu::DispatchCapabilities::Transfer,
                    priority: gpu::Priority::Medium,
                }],
                extensions: gpu::DeviceExtensions::default(),
                ..Default::default()
            })
            .expect("Failed to create device");

        let dispatcher = dispatchers.into_iter().next().unwrap();

        let swapchain = instance
            .create_swapchain(gpu::SwapchainCreateDesc {
                resource_manager: resource_manager.clone(),
                surface: surface.clone(),
                image_count: 2,
                extent: gpu::Extent2D {
                    width: WINDOW_WIDTH,
                    height: WINDOW_HEIGHT,
                },
                format: gpu::ImageFormat::B8G8R8A8SRGB,
                present_mode: gpu::PresentMode::Fifo,
                usage: gpu::ImageUsage::ColorAttachment,
                old_swapchain: None,
            })
            .expect("Failed to create swapchain");

        // Create depth texture
        let depth_texture = resource_manager
            .create_texture(&gpu::TextureDesc {
                debug_name: Some("depth_buffer".to_string()),
                dimensions: [WINDOW_WIDTH, WINDOW_HEIGHT, 1],
                format: gpu::ImageFormat::D32Float,
                usage: gpu::ImageUsage::DepthStencilAttachment,
                ..Default::default()
            })
            .expect("Failed to create depth texture");

        // Transition depth texture layout
        let cmd = dispatcher
            .begin_command_buffer()
            .expect("Failed to begin command buffer");
        cmd.insert_barriers(&[gpu::types::BarrierDesc {
            barrier_type: gpu::types::BarrierType::Image {
                texture: depth_texture,
                old_layout: gpu::types::ImageLayout::Undefined,
                new_layout: gpu::types::ImageLayout::DepthStencilAttachment,
                queue_transfer: None,
            },
            src_stage: gpu::types::PipelineStage::empty(),
            dst_stage: gpu::types::PipelineStage::FragmentTests,
        }])
        .expect("Failed to insert depth barrier");
        dispatcher
            .submit_command_buffer(cmd)
            .expect("Failed to submit depth transition");

        // Create default white texture for meshes without textures
        let (default_texture, default_texture_index) =
            create_default_texture::<A>(&mut resource_manager, &dispatcher);

        // Create MVP buffer
        let mvp_buffer = resource_manager
            .create_buffer(&gpu::BufferDesc {
                debug_name: Some("mvp_buffer".to_string()),
                size: std::mem::size_of::<MvpBuffer>(),
                usage: gpu::BufferUsage::Storage,
                location: gpu::MemoryLocation::CpuToGpu,
                ..Default::default()
            })
            .expect("Failed to create MVP buffer");

        let mvp_gpu_ptr = resource_manager
            .buffer_gpu_ptr(mvp_buffer)
            .expect("Failed to get MVP buffer GPU ptr");

        // Load scene
        let asset_path = format!("{}/assets/Sponza.gltf", env!("CARGO_MANIFEST_DIR"));
        let scene = Scene::load_gltf::<A>(&asset_path, &mut resource_manager, &dispatcher)
            .expect("Failed to load Sponza scene");

        info!(
            "Scene loaded: {} meshes, {} materials, {} textures",
            scene.meshes.len(),
            scene.materials.len(),
            scene.textures.len()
        );

        // Create shader
        let shader = resource_manager
            .create_shader(&gpu::ShaderDesc {
                debug_name: Some("sponza_shader".to_string()),
                pipeline_type: gpu::PipelineType::Graphics,
                stages: &[
                    gpu::ShaderEntry {
                        stage: gpu::ShaderStage::Vertex,
                        byte_code: include_bytes!("../shaders/bin/sponza.vert.spv"),
                        entry_point: "main".to_string(),
                    },
                    gpu::ShaderEntry {
                        stage: gpu::ShaderStage::Fragment,
                        byte_code: include_bytes!("../shaders/bin/sponza.frag.spv"),
                        entry_point: "main".to_string(),
                    },
                ],
                graphics_state: Some(gpu::GraphicsStateDesc {
                    color_formats: &[swapchain.image_format()],
                    depth_stencil_format: Some(gpu::ImageFormat::D32Float),
                    depth_test: Some(gpu::DepthTest {
                        compare: gpu::CompareOp::LessOrEqual,
                        write: true,
                        ..Default::default()
                    }),
                    front_face: gpu::FrontFace::CounterClockwise,
                    enable_cull: true,
                    ..Default::default()
                }),
            })
            .expect("Failed to create shader");

        // Initialize fly camera at a good viewing position for Sponza
        let mut fly_camera = FlyCamera::new(glam::Vec3::new(0.0, 2.0, 0.0));
        fly_camera.set_aspect_ratio(WINDOW_WIDTH, WINDOW_HEIGHT);

        self.state = Some(AppState {
            swapchain,
            dispatcher,
            resource_manager,
            shader,
            depth_texture,
            mvp_buffer,
            mvp_gpu_ptr,
            scene,
            default_texture,
            default_texture_index,
            fly_camera,
            input: InputState::new(),
            last_frame_time: Instant::now(),
            window,
        });
    }

    fn device_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        let state = match self.state.as_mut() {
            Some(s) => s,
            None => return,
        };

        match event {
            DeviceEvent::MouseMotion { delta } => {
                state.input.handle_cursor_moved(delta.0, delta.1);
            },
            _ => { }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let state = match self.state.as_mut() {
            Some(s) => s,
            None => return,
        };

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                state.input.handle_keyboard(&event);

                // Release cursor on Escape
                if state.input.escape_pressed() {
                    state.input.release_cursor();
                    let _ = state.window.set_cursor_grab(CursorGrabMode::None);
                    state.window.set_cursor_visible(true);
                }
            }
            WindowEvent::MouseInput { button, state: btn_state, .. } => {
                if state.input.handle_mouse_button(button, btn_state) {
                    // Cursor capture state changed
                    if state.input.is_cursor_captured() {
                        let _ = state.window.set_cursor_grab(CursorGrabMode::Locked);
                        state.window.set_cursor_visible(false);
                    } else {
                        let _ = state.window.set_cursor_grab(CursorGrabMode::None);
                        state.window.set_cursor_visible(true);
                    }
                }
            }
            WindowEvent::Resized(new_size) => {
                state
                    .fly_camera
                    .set_aspect_ratio(new_size.width, new_size.height);
            }
            WindowEvent::RedrawRequested => {
                // Calculate delta time
                let now = Instant::now();
                let dt = now.duration_since(state.last_frame_time).as_secs_f32();
                state.last_frame_time = now;

                // Update camera
                state.fly_camera.update(&mut state.input, dt);

                self.frame += 1;
                if self.frame % 120 == 0 {
                    info!(
                        "Frame: {}, FPS: {:.1}, Camera: {:?}",
                        self.frame,
                        1.0 / dt,
                        state.fly_camera.position
                    );
                }

                // Render frame
                render_frame(state);

                state.window.request_redraw();
            }
            _ => {}
        }
    }
}

fn create_default_texture<A: gpu::Api>(
    resource_manager: &mut A::ResourceManager,
    dispatcher: &A::Dispatcher,
) -> (gpu::Handle<gpu::Texture>, u32) {
    // Create a 1x1 white texture
    let white_pixel: [u8; 4] = [255, 255, 255, 255];

    let texture = resource_manager
        .create_texture(&gpu::TextureDesc {
            debug_name: Some("default_white".to_string()),
            dimensions: [1, 1, 1],
            format: gpu::ImageFormat::R8G8B8A8Unorm,
            usage: gpu::ImageUsage::Sampled | gpu::ImageUsage::TransferDst | gpu::ImageUsage::Storage,
            ..Default::default()
        })
        .expect("Failed to create default texture");

    let staging = resource_manager
        .create_buffer(&gpu::BufferDesc {
            debug_name: Some("default_staging".to_string()),
            size: 4,
            usage: gpu::BufferUsage::TransferSrc,
            location: gpu::MemoryLocation::CpuToGpu,
            ..Default::default()
        })
        .expect("Failed to create staging buffer");

    resource_manager
        .copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
            slice: &white_pixel,
            buffer: staging,
            offset: 0,
        })
        .expect("Failed to copy to staging");

    let mut cmd = dispatcher
        .begin_command_buffer()
        .expect("Failed to begin command buffer");

    cmd.insert_barriers(&[gpu::types::BarrierDesc {
        barrier_type: gpu::types::BarrierType::Image {
            texture,
            old_layout: gpu::types::ImageLayout::Undefined,
            new_layout: gpu::types::ImageLayout::TransferDst,
            queue_transfer: None,
        },
        src_stage: gpu::types::PipelineStage::empty(),
        dst_stage: gpu::types::PipelineStage::Transfer,
    }])
    .expect("Failed to insert barrier");

    cmd.copy_texture(&gpu::TextureCopyDesc {
        direction: gpu::TextureCopyDirection::BufferToTexture,
        texture,
        buffer: staging,
        regions: &[gpu::TextureCopyRegion {
            buffer_offset: 0,
            image_subresource: gpu::ImageSubresourceLayers::default(),
            image_extent: gpu::Extent3D {
                width: 1,
                height: 1,
                depth: 1,
            },
            ..Default::default()
        }],
    })
    .expect("Failed to copy texture");

    cmd.insert_barriers(&[gpu::types::BarrierDesc {
        barrier_type: gpu::types::BarrierType::Image {
            texture,
            old_layout: gpu::types::ImageLayout::TransferDst,
            new_layout: gpu::types::ImageLayout::General,
            queue_transfer: None,
        },
        src_stage: gpu::types::PipelineStage::Transfer,
        dst_stage: gpu::types::PipelineStage::FragmentShader,
    }])
    .expect("Failed to insert barrier");

    dispatcher
        .submit_command_buffer(cmd)
        .expect("Failed to submit");

    let bindless_index = resource_manager
        .texture_bindless_index(texture)
        .expect("Failed to get bindless index");

    (texture, bindless_index)
}

fn render_frame<A: gpu::Api>(state: &mut AppState<A>) {
    // Update MVP buffer
    let view_proj = state.fly_camera.view_projection();

    let mut cmd = state
        .dispatcher
        .begin_command_buffer()
        .expect("Failed to begin command buffer");

    let swapchain_image = cmd
        .bind_swapchain(&state.swapchain)
        .expect("Failed to bind swapchain");

    let pass_renderer = cmd
        .begin_rendering(gpu::PassRendererDesc {
            draw_area: gpu::DrawArea {
                draw_count: 1,
                ..Default::default()
            },
            color_attachments: &[swapchain_image],
            depth_stencil_attachment: Some(state.depth_texture),
        })
        .expect("Failed to begin rendering");

    // Draw each mesh
    for mesh in &state.scene.meshes {
        // Update MVP for this mesh
        let mvp_data = MvpBuffer {
            model: mesh.transform.to_cols_array_2d(),
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: state.fly_camera.position.to_array(),
            _pad: 0.0,
        };

        state
            .resource_manager
            .copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
                slice: std::slice::from_ref(&mvp_data),
                buffer: state.mvp_buffer,
                offset: 0,
            })
            .expect("Failed to update MVP buffer");

        // Get texture index
        let texture_index = mesh
            .material_index
            .and_then(|mi| state.scene.materials.get(mi))
            .and_then(|mat| mat.base_color_texture)
            .and_then(|ti| state.scene.texture_bindless_indices.get(ti as usize).copied())
            .unwrap_or(state.default_texture_index);

        // Get material properties
        let material = mesh
            .material_index
            .and_then(|mi| state.scene.materials.get(mi));
        let base_color_factor = material
            .map(|mat| mat.base_color_factor)
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let alpha_cutoff = material
            .map(|mat| mat.alpha_cutoff)
            .unwrap_or(0.0);

        let push_constants = PushConstants {
            vertex_buffer_ptr: mesh.vertex_gpu_ptr,
            mvp_buffer_ptr: state.mvp_gpu_ptr,
            texture_index,
            sampler_index: 0, // LinearRepeat sampler
            _padding: [0; 2],
            base_color_factor,
            alpha_cutoff,
        };

        let push_data = PushData {
            bytes: SmallVec::from_slice(unsafe {
                std::slice::from_raw_parts(
                    &push_constants as *const _ as *const u8,
                    std::mem::size_of::<PushConstants>(),
                )
            }),
        };

        pass_renderer
            .draw(&gpu::DrawDesc {
                shader: state.shader,
                push_data: Some(push_data),
                index_count: mesh.vertex_count,
                ..Default::default()
            })
            .expect("Failed to draw mesh");
    }

    cmd.end_rendering(pass_renderer)
        .expect("Failed to end rendering");
    state
        .dispatcher
        .submit_command_buffer(cmd)
        .expect("Failed to submit command buffer");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder()
        .filter_level(LevelFilter::Debug)
        .try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App::<gpu::VulkanApi> {
        state: None,
        frame: 0,
    };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
