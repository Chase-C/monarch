use log::{LevelFilter, debug, info};

use monarch_gpu::traits::*;
use monarch_gpu::types::PushData;

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

const WIDTH: u32 = 720;
const HEIGHT: u32 = 480;

#[repr(C)]
#[derive(Clone, Copy)]
struct TriangleComputePushConstants {
    vertex_buffer_ptr: u64,
    texture_index: u32,
    sampler_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct StorageImagePushConstants {
    texture_index: u32,
}

struct AppState<A: monarch_gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub compute_shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub storage_shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub graphics_shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub vertex_gpu_ptr: u64,
    pub storage_texture: monarch_gpu::Handle<monarch_gpu::Texture>,
    pub texture_index: u32,
    pub sampler_index: u32,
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
                .with_inner_size(winit::dpi::LogicalSize::new(WIDTH as f64, HEIGHT as f64))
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
                            | monarch_gpu::DispatchCapabilities::Compute,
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
                        width: WIDTH,
                        height: HEIGHT,
                    };
                    desc
                })
                .expect("Failed to create swapchain");

            // Create vertex buffer for 3 vertices
            // Each vertex has: vec2 position + vec3 color = 5 floats
            let vertex_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("compute_triangle_vertices".to_string()),
                    size: 3 * 5 * std::mem::size_of::<f32>(), // 3 vertices * 8 floats * 4 bytes
                    usage: monarch_gpu::BufferUsage::Storage,
                    location: monarch_gpu::MemoryLocation::GpuOnly,
                    ..Default::default()
                })
                .expect("Failed to create vertex buffer");

            // Get GPU pointer for bindless access
            let vertex_gpu_ptr = resource_manager
                .buffer_gpu_ptr(vertex_buffer)
                .expect("Failed to get vertex buffer GPU pointer");

            info!("Vertex buffer GPU address: 0x{:x}", vertex_gpu_ptr);

            let storage_texture = resource_manager
                .create_texture(&monarch_gpu::TextureDesc {
                    debug_name: Some("compute_storage_pattern".to_string()),
                    dimensions: [WIDTH, HEIGHT, 1],
                    usage: monarch_gpu::ImageUsage::Storage | monarch_gpu::ImageUsage::Sampled,
                    ..Default::default()
                })
                .expect("Failed to create storage texture");
            let texture_index = resource_manager
                .texture_bindless_index(storage_texture)
                .expect("Failed to get texture bindless index");
            let sampler = resource_manager
                .create_sampler(&monarch_gpu::SamplerDesc::linear_repeat())
                .expect("Failed to create sampler");
            let sampler_index = resource_manager
                .sampler_bindless_index(sampler)
                .expect("Failed to get sampler bindless index");

            info!("Storage texture bindless index: {}", texture_index);

            // Create compute shader for vertex and storage image generation (bindless)
            let compute_shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc {
                    debug_name: Some("triangle_gen".to_string()),
                    pipeline_type: monarch_gpu::PipelineType::Compute,
                    stages: &[monarch_gpu::ShaderEntry {
                        stage: monarch_gpu::ShaderStage::Compute,
                        byte_code: include_bytes!("shaders/bin/triangle_compute.comp.spv"),
                        entry_point: "main".to_string(),
                    }],
                    graphics_state: None,
                })
                .expect("Failed to create compute shader");

            info!("Created compute shader");

            let storage_shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc {
                    debug_name: Some("storage_image_write".to_string()),
                    pipeline_type: monarch_gpu::PipelineType::Compute,
                    stages: &[monarch_gpu::ShaderEntry {
                        stage: monarch_gpu::ShaderStage::Compute,
                        byte_code: include_bytes!("shaders/bin/triangle_compute_storage.comp.spv"),
                        entry_point: "main".to_string(),
                    }],
                    graphics_state: None,
                })
                .expect("Failed to create storage image shader");

            info!("Created storage image shader");

            // Create graphics shader for rendering (bindless)
            let graphics_shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc {
                    debug_name: Some("triangle_compute".to_string()),
                    pipeline_type: monarch_gpu::PipelineType::Graphics,
                    stages: &[
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Vertex,
                            byte_code: include_bytes!("shaders/bin/triangle_compute.vert.spv"),
                            entry_point: "main".to_string(),
                        },
                        monarch_gpu::ShaderEntry {
                            stage: monarch_gpu::ShaderStage::Fragment,
                            byte_code: include_bytes!("shaders/bin/triangle_compute.frag.spv"),
                            entry_point: "main".to_string(),
                        },
                    ],
                    graphics_state: Some(monarch_gpu::GraphicsStateDesc {
                        color_formats: &[swapchain.image_format()],
                        ..Default::default()
                    }),
                })
                .expect("Failed to create graphics shader");

            info!("Created graphics shader");

            self.state = Some(AppState::<A> {
                swapchain,
                compute_shader,
                storage_shader,
                graphics_shader,
                vertex_gpu_ptr,
                storage_texture,
                texture_index,
                sampler_index,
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
                let mut command_buffer = state
                    .dispatcher
                    .begin_command_buffer()
                    .expect("Failed to begin command buffer");

                let push_constants = TriangleComputePushConstants {
                    vertex_buffer_ptr: state.vertex_gpu_ptr,
                    texture_index: state.texture_index,
                    sampler_index: state.sampler_index,
                };
                let push_data = PushData::from(&push_constants);
                let storage_push_data = PushData::from(&StorageImagePushConstants {
                    texture_index: state.texture_index,
                });

                // Generate vertices and a sampled storage image with compute shader on first frame.
                if !state.vertices_generated {
                    info!("Generating triangle vertices and storage texture with compute shader...");

                    command_buffer
                        .insert_barriers(&[monarch_gpu::types::BarrierDesc {
                            barrier_type: monarch_gpu::types::BarrierType::Image {
                                texture: state.storage_texture,
                                old_layout: monarch_gpu::types::ImageLayout::Undefined,
                                new_layout: monarch_gpu::types::ImageLayout::General,
                                queue_transfer: None,
                            },
                            src_stage: monarch_gpu::types::PipelineStage::empty(),
                            dst_stage: monarch_gpu::types::PipelineStage::ComputeShader,
                        }])
                        .expect("Failed to transition storage texture");

                    command_buffer
                        .dispatch_compute(monarch_gpu::ComputeDispatchDesc {
                            shader: state.compute_shader,
                            push_data: Some(push_data.clone()),
                            workgroups: [3, 1, 1],
                        })
                        .expect("Failed to dispatch vertex compute");

                    command_buffer
                        .dispatch_compute(monarch_gpu::ComputeDispatchDesc {
                            shader: state.storage_shader,
                            push_data: Some(storage_push_data),
                            workgroups: [WIDTH.div_ceil(8), HEIGHT.div_ceil(8), 1],
                        })
                        .expect("Failed to dispatch storage image compute");

                    command_buffer
                        .insert_barriers(&[monarch_gpu::types::BarrierDesc {
                            barrier_type: monarch_gpu::types::BarrierType::Image {
                                texture: state.storage_texture,
                                old_layout: monarch_gpu::types::ImageLayout::General,
                                new_layout: monarch_gpu::types::ImageLayout::General,
                                queue_transfer: None,
                            },
                            src_stage: monarch_gpu::types::PipelineStage::ComputeShader,
                            dst_stage: monarch_gpu::types::PipelineStage::FragmentShader,
                        }])
                        .expect("Failed to make storage image output visible");

                    state.vertices_generated = true;
                    info!("Vertices and storage texture generated!");
                }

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

                // Render the triangle using push constants for bindless access
                pass_renderer
                    .draw(&monarch_gpu::DrawDesc {
                        shader: state.graphics_shader,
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
