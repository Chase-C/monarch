use log::{LevelFilter, debug, info};

use monarch_gpu::traits::*;
use monarch_gpu::types::{IndirectDrawIndexedCommand, PushData};

use glam::{Mat4, Quat, Vec3};
use raw_window_handle::HasDisplayHandle;
use smallvec::SmallVec;
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

const INSTANCE_COUNT: u32 = 750;

// Per-instance data (80 bytes, indexed by gl_InstanceIndex)
#[repr(C)]
#[derive(Clone, Copy)]
struct InstanceData {
    model_matrix: [[f32; 4]; 4], // 64 bytes
    color: [f32; 4],             // 16 bytes
}

// Cube vertex (16 bytes)
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 4],
}

// Push constants (32 bytes)
#[repr(C)]
#[derive(Clone, Copy)]
struct PushConstants {
    vertex_buffer_ptr: u64,
    instance_buffer_ptr: u64,
    view_proj_ptr: u64,
    time: f32,
    _pad0: f32,
}

// View-projection matrix buffer
#[repr(C)]
#[derive(Clone, Copy)]
struct ViewProjBuffer {
    matrix: [[f32; 4]; 4],
}

/// Generate cube vertices (8 unique vertices)
fn make_cube_vertices(size: f32) -> Vec<Vertex> {
    let half = size / 2.0;
    vec![
        // Front face vertices
        Vertex {
            pos: [-half, -half, half, 1.0],
        }, // 0: front-bottom-left
        Vertex {
            pos: [half, -half, half, 1.0],
        }, // 1: front-bottom-right
        Vertex {
            pos: [half, half, half, 1.0],
        }, // 2: front-top-right
        Vertex {
            pos: [-half, half, half, 1.0],
        }, // 3: front-top-left
        // Back face vertices
        Vertex {
            pos: [-half, -half, -half, 1.0],
        }, // 4: back-bottom-left
        Vertex {
            pos: [half, -half, -half, 1.0],
        }, // 5: back-bottom-right
        Vertex {
            pos: [half, half, -half, 1.0],
        }, // 6: back-top-right
        Vertex {
            pos: [-half, half, -half, 1.0],
        }, // 7: back-top-left
    ]
}

/// Generate cube indices (36 indices for 12 triangles)
fn make_cube_indices() -> Vec<u32> {
    vec![
        0, 1, 2, 2, 3, 0, // Front face
        1, 5, 6, 6, 2, 1, // Right face
        5, 4, 7, 7, 6, 5, // Back face
        4, 0, 3, 3, 7, 4, // Left face
        3, 2, 6, 6, 7, 3, // Top face
        4, 5, 1, 1, 0, 4, // Bottom face
    ]
}

/// Generate instance data for a grid of cubes with random rotations and colors
fn generate_instances(count: u32) -> Vec<InstanceData> {
    use std::f32::consts::PI;

    // Calculate grid dimensions (roughly cubic arrangement)
    let side = (count as f32).cbrt().ceil() as u32;
    let spacing = 2.5;

    // Simple pseudo-random number generator (deterministic for reproducibility)
    let mut seed: u32 = 12345;
    let mut random = || -> f32 {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        seed as f32 / u32::MAX as f32
    };

    let mut instances = Vec::with_capacity(count as usize);
    let offset = (side as f32 - 1.0) * spacing / 2.0;

    for i in 0..count {
        let x = (i % side) as f32;
        let y = (i / side % side) as f32;
        let z = (i / (side * side)) as f32;

        // Add random jitter to break up the grid
        let jitter = 2.0;
        let position = Vec3::new(
            x * spacing - offset + (random() - 0.5) * jitter,
            y * spacing - offset + (random() - 0.5) * jitter,
            z * spacing - offset + (random() - 0.5) * jitter,
        );

        // Random rotation
        let rotation = Quat::from_euler(
            glam::EulerRot::XYZ,
            random() * 2.0 * PI,
            random() * 2.0 * PI,
            random() * 2.0 * PI,
        );

        let model_matrix = Mat4::from_rotation_translation(rotation, position);

        // Random color with full alpha
        let color = [0.2 + random() * 0.8, 0.2 + random() * 0.8, 0.2 + random() * 0.8, 1.0];

        instances.push(InstanceData {
            model_matrix: model_matrix.to_cols_array_2d(),
            color,
        });
    }

    instances
}

/// Generate indirect draw commands (one per instance)
fn generate_draw_commands(count: u32) -> Vec<IndirectDrawIndexedCommand> {
    (0..count)
        .map(|i| {
            IndirectDrawIndexedCommand {
                index_count: 36,   // 12 triangles * 3 indices
                instance_count: 1, // One instance per command
                first_index: 0,
                vertex_offset: 0,
                first_instance: i, // Instance index for bindless lookup
            }
        })
        .collect()
}

struct AppState<A: monarch_gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub resource_manager: A::ResourceManager,
    pub shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub depth_texture: monarch_gpu::Handle<monarch_gpu::Texture>,
    pub index_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub draw_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub count_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub view_proj_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub vertex_gpu_ptr: u64,
    pub instance_gpu_ptr: u64,
    pub view_proj_gpu_ptr: u64,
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
            let title = "Monarch GPU Indirect Draw Example";
            let window_attrs = Window::default_attributes()
                .with_title(title)
                .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0))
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
                            | monarch_gpu::DispatchCapabilities::Present
                            | monarch_gpu::DispatchCapabilities::Transfer,
                        priority: monarch_gpu::Priority::Medium,
                    }],
                    queue_families: Some(&selected.queue_families),
                    extensions: monarch_gpu::DeviceExtensions::default(),
                })
                .expect("Failed to create device");

            let dispatcher = dispatchers.into_iter().next().unwrap();

            let swapchain = instance
                .create_swapchain({
                    let mut desc = monarch_gpu::SwapchainCreateDesc::new(resource_manager.clone(), surface.clone());
                    desc.image_count = 4;
                    desc.extent = monarch_gpu::Extent2D {
                        width: 1280,
                        height: 720,
                    };
                    desc
                })
                .expect("Failed to create swapchain");

            // Create depth texture
            let depth_texture = resource_manager
                .create_texture(&monarch_gpu::TextureDesc {
                    debug_name: Some("depth_buffer".to_string()),
                    dimensions: [1280, 720, 1],
                    format: monarch_gpu::ImageFormat::D32Float,
                    usage: monarch_gpu::ImageUsage::DepthStencilAttachment,
                    ..Default::default()
                })
                .expect("Failed to create depth texture");

            // Create vertex buffer
            let vertices = make_cube_vertices(1.0);
            let vertex_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("cube_vertices".to_string()),
                    size: vertices.len() * std::mem::size_of::<Vertex>(),
                    usage: monarch_gpu::BufferUsage::Storage,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create vertex buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: &vertices,
                    buffer: vertex_buffer,
                    offset: 0,
                })
                .expect("Failed to copy vertex data");

            let vertex_gpu_ptr = resource_manager
                .buffer_gpu_ptr(vertex_buffer)
                .expect("Failed to get vertex buffer GPU pointer");

            // Create index buffer
            let indices = make_cube_indices();
            let index_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("cube_indices".to_string()),
                    size: indices.len() * std::mem::size_of::<u32>(),
                    usage: monarch_gpu::BufferUsage::Index,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create index buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: &indices,
                    buffer: index_buffer,
                    offset: 0,
                })
                .expect("Failed to copy index data");

            // Create instance data buffer
            let instances = generate_instances(INSTANCE_COUNT);
            let instance_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("instance_data".to_string()),
                    size: instances.len() * std::mem::size_of::<InstanceData>(),
                    usage: monarch_gpu::BufferUsage::Storage,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create instance buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: &instances,
                    buffer: instance_buffer,
                    offset: 0,
                })
                .expect("Failed to copy instance data");

            let instance_gpu_ptr = resource_manager
                .buffer_gpu_ptr(instance_buffer)
                .expect("Failed to get instance buffer GPU pointer");

            // Create draw commands buffer
            let draw_commands = generate_draw_commands(INSTANCE_COUNT);
            let draw_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("draw_commands".to_string()),
                    size: draw_commands.len() * std::mem::size_of::<IndirectDrawIndexedCommand>(),
                    usage: monarch_gpu::BufferUsage::Storage | monarch_gpu::BufferUsage::Indirect,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create draw buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: &draw_commands,
                    buffer: draw_buffer,
                    offset: 0,
                })
                .expect("Failed to copy draw commands");

            // Create draw count buffer (single u32)
            let draw_count: u32 = INSTANCE_COUNT;
            let count_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("draw_count".to_string()),
                    size: std::mem::size_of::<u32>(),
                    usage: monarch_gpu::BufferUsage::Storage | monarch_gpu::BufferUsage::Indirect,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create count buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: std::slice::from_ref(&draw_count),
                    buffer: count_buffer,
                    offset: 0,
                })
                .expect("Failed to copy draw count");

            // Create view-projection buffer
            let view_proj_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("view_proj".to_string()),
                    size: std::mem::size_of::<ViewProjBuffer>(),
                    usage: monarch_gpu::BufferUsage::Storage,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })
                .expect("Failed to create view-proj buffer");

            let view_proj_gpu_ptr = resource_manager
                .buffer_gpu_ptr(view_proj_buffer)
                .expect("Failed to get view-proj buffer GPU pointer");

            // Transition depth buffer to proper layout
            let mut command_buffer = dispatcher
                .begin_command_buffer()
                .expect("Failed to begin command buffer");

            command_buffer
                .insert_barriers(&[monarch_gpu::types::BarrierDesc {
                    barrier_type: monarch_gpu::types::BarrierType::Image {
                        texture: depth_texture,
                        old_layout: monarch_gpu::types::ImageLayout::Undefined,
                        new_layout: monarch_gpu::types::ImageLayout::DepthStencilAttachment,
                        queue_transfer: None,
                    },
                    src_stage: monarch_gpu::types::PipelineStage::empty(),
                    dst_stage: monarch_gpu::types::PipelineStage::FragmentTests,
                }])
                .expect("Failed to insert depth buffer barrier");

            dispatcher
                .submit_command_buffer(command_buffer)
                .expect("Failed to submit initial command buffer");

            // Create graphics shader
            let shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc {
                    debug_name: Some("indirect_draw_shader".to_string()),
                    pipeline_type: monarch_gpu::PipelineType::Graphics,
                    stages: &[
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Vertex,
                            byte_code: include_bytes!("shaders/bin/indirect_draw.vert.spv"),
                            entry_point: "main".to_string(),
                        },
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Fragment,
                            byte_code: include_bytes!("shaders/bin/indirect_draw.frag.spv"),
                            entry_point: "main".to_string(),
                        },
                    ],
                    graphics_state: Some(monarch_gpu::GraphicsStateDesc {
                        color_formats: &[swapchain.image_format()],
                        depth_stencil_format: Some(monarch_gpu::ImageFormat::D32Float),
                        depth_test: Some(monarch_gpu::DepthTest {
                            compare: monarch_gpu::CompareOp::LessOrEqual,
                            write: true,
                            ..Default::default()
                        }),
                        enable_cull: true,
                        ..Default::default()
                    }),
                })
                .expect("Failed to create shader");

            info!("Initialized indirect draw example with {} instances", INSTANCE_COUNT);
            info!("Using single draw_indexed_indirect_count call");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                depth_texture,
                index_buffer,
                draw_buffer,
                count_buffer,
                view_proj_buffer,
                vertex_gpu_ptr,
                instance_gpu_ptr,
                view_proj_gpu_ptr,
                dispatcher,
                resource_manager,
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

                // Calculate view-projection matrix (static camera looking at origin)
                let view = Mat4::look_at_rh(Vec3::new(0.0, 15.0, 30.0), Vec3::ZERO, Vec3::Y);
                let proj = Mat4::perspective_rh(45.0_f32.to_radians(), 1280.0 / 720.0, 0.1, 100.0);
                let view_proj = proj * view;

                // Update view-projection buffer
                let view_proj_data = ViewProjBuffer {
                    matrix: view_proj.to_cols_array_2d(),
                };

                state
                    .resource_manager
                    .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                        slice: std::slice::from_ref(&view_proj_data),
                        buffer: state.view_proj_buffer,
                        offset: 0,
                    })
                    .expect("Failed to update view-proj buffer");

                let mut command_buffer = state
                    .dispatcher
                    .begin_command_buffer()
                    .expect("Failed to begin command buffer");

                let swapchain_image = command_buffer
                    .bind_swapchain(&state.swapchain)
                    .expect("Failed to bind swapchain image");

                // Push constants for bindless access
                let time = self.frame as f32 / 60.0; // Assuming ~60 FPS
                let push_constants = PushConstants {
                    vertex_buffer_ptr: state.vertex_gpu_ptr,
                    instance_buffer_ptr: state.instance_gpu_ptr,
                    view_proj_ptr: state.view_proj_gpu_ptr,
                    time,
                    _pad0: 0.0,
                };

                let push_data = PushData {
                    bytes: SmallVec::from_slice(unsafe {
                        std::slice::from_raw_parts(
                            &push_constants as *const _ as *const u8,
                            std::mem::size_of::<PushConstants>(),
                        )
                    }),
                };

                let mut pass_renderer = command_buffer
                    .begin_rendering(monarch_gpu::PassRendererDesc {
                        draw_area: monarch_gpu::DrawArea {
                            draw_count: INSTANCE_COUNT,
                            ..Default::default()
                        },
                        color_attachments: &[monarch_gpu::ColorTarget {
                            texture: swapchain_image,
                            ..Default::default()
                        }],
                        depth_stencil_attachment: Some(monarch_gpu::DepthTarget {
                            texture: state.depth_texture,
                            ..Default::default()
                        }),
                    })
                    .expect("Failed to begin rendering");

                // Draw all cubes with a single indirect draw call
                pass_renderer
                    .draw_indirect(&monarch_gpu::types::IndirectDrawDesc {
                        shader: state.shader,
                        push_data: Some(push_data),
                        draw_buffer: state.draw_buffer,
                        draw_offset: 0,
                        count_buffer: state.count_buffer,
                        count_offset: 0,
                        max_draw_count: INSTANCE_COUNT,
                        stride: std::mem::size_of::<IndirectDrawIndexedCommand>() as u32,
                        index_buffer: Some(state.index_buffer),
                    })
                    .expect("Failed to draw indirect");

                drop(pass_renderer);
                command_buffer.end_rendering().expect("Failed to end rendering");
                state
                    .dispatcher
                    .submit_command_buffer(command_buffer)
                    .expect("Failed to submit command buffer");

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
