use log::{LevelFilter, debug, info};

use monarch_gpu::traits::*;
use glam::{Mat4, Vec3};

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

#[derive(Clone, Debug, Copy)]
struct Vertex {
    pos: [f32; 4],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Debug, Copy)]
struct UniformBuffer {
    mvp_matrix: [[f32; 4]; 4],
}

fn make_cube(size: f32) -> Vec<Vertex> {
    // AIDEV-NOTE: Generate cube with proper UV coordinates per face for texture sampling
    let half = size / 2.0;

    // Generate vertices with proper UV coordinates for each face
    vec![
        // Front face (z = +half)
        Vertex { pos: [-half, -half, half, 1.0], uv: [0.0, 1.0] }, // 0
        Vertex { pos: [half, -half, half, 1.0], uv: [1.0, 1.0] },  // 1
        Vertex { pos: [half, half, half, 1.0], uv: [1.0, 0.0] },   // 2
        Vertex { pos: [half, half, half, 1.0], uv: [1.0, 0.0] },   // 2
        Vertex { pos: [-half, half, half, 1.0], uv: [0.0, 0.0] },  // 3
        Vertex { pos: [-half, -half, half, 1.0], uv: [0.0, 1.0] }, // 0

        // Right face (x = +half)
        Vertex { pos: [half, -half, half, 1.0], uv: [0.0, 1.0] },  // 1
        Vertex { pos: [half, -half, -half, 1.0], uv: [1.0, 1.0] }, // 5
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0] },  // 6
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0] },  // 6
        Vertex { pos: [half, half, half, 1.0], uv: [0.0, 0.0] },   // 2
        Vertex { pos: [half, -half, half, 1.0], uv: [0.0, 1.0] },  // 1

        // Back face (z = -half)
        Vertex { pos: [half, -half, -half, 1.0], uv: [0.0, 1.0] }, // 5
        Vertex { pos: [-half, -half, -half, 1.0], uv: [1.0, 1.0] },// 4
        Vertex { pos: [-half, half, -half, 1.0], uv: [1.0, 0.0] }, // 7
        Vertex { pos: [-half, half, -half, 1.0], uv: [1.0, 0.0] }, // 7
        Vertex { pos: [half, half, -half, 1.0], uv: [0.0, 0.0] },  // 6
        Vertex { pos: [half, -half, -half, 1.0], uv: [0.0, 1.0] }, // 5

        // Left face (x = -half)
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0] },// 4
        Vertex { pos: [-half, -half, half, 1.0], uv: [1.0, 1.0] }, // 0
        Vertex { pos: [-half, half, half, 1.0], uv: [1.0, 0.0] },  // 3
        Vertex { pos: [-half, half, half, 1.0], uv: [1.0, 0.0] },  // 3
        Vertex { pos: [-half, half, -half, 1.0], uv: [0.0, 0.0] }, // 7
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0] },// 4

        // Top face (y = +half)
        Vertex { pos: [-half, half, half, 1.0], uv: [0.0, 1.0] },  // 3
        Vertex { pos: [half, half, half, 1.0], uv: [1.0, 1.0] },   // 2
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0] },  // 6
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0] },  // 6
        Vertex { pos: [-half, half, -half, 1.0], uv: [0.0, 0.0] }, // 7
        Vertex { pos: [-half, half, half, 1.0], uv: [0.0, 1.0] },  // 3

        // Bottom face (y = -half)
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0] },// 4
        Vertex { pos: [half, -half, -half, 1.0], uv: [1.0, 1.0] }, // 5
        Vertex { pos: [half, -half, half, 1.0], uv: [1.0, 0.0] },  // 1
        Vertex { pos: [half, -half, half, 1.0], uv: [1.0, 0.0] },  // 1
        Vertex { pos: [-half, -half, half, 1.0], uv: [0.0, 0.0] }, // 0
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0] },// 4
    ]
}

struct AppState<A: monarch_gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub resource_manager: A::ResourceManager,
    pub shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub vertex_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub uniform_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub texture: monarch_gpu::Handle<monarch_gpu::Texture>,
    pub depth_texture: monarch_gpu::Handle<monarch_gpu::Texture>,
    pub bind_group: monarch_gpu::Handle<monarch_gpu::BindGroup>,
    pub uniform_bind_group: monarch_gpu::Handle<monarch_gpu::BindGroup>,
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
            let title = "Monarch GPU Texture Example";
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
                            | monarch_gpu::DispatchCapabilities::Present,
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

            let texture_bind_group_layout = resource_manager
                .create_bind_group_layout(&monarch_gpu::BindGroupLayoutDesc {
                    bindings: vec![monarch_gpu::BindingLayout {
                        binding_type: monarch_gpu::BindingType::CombinedImageSampler,
                        count: 1,
                        shader_stage: monarch_gpu::ShaderStage::Fragment,
                    }],
                    variable_binding: None,
                })
                .expect("Failed to create texture bind group layout");

            let uniform_bind_group_layout = resource_manager
                .create_bind_group_layout(&monarch_gpu::BindGroupLayoutDesc {
                    bindings: vec![monarch_gpu::BindingLayout {
                        binding_type: monarch_gpu::BindingType::UniformBuffer,
                        count: 1,
                        shader_stage: monarch_gpu::ShaderStage::Vertex,
                    }],
                    variable_binding: None,
                })
                .expect("Failed to create uniform bind group layout");

            let shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc::Graphics {
                    debug_name: Some("texture".to_string()),
                    vertex_shader: monarch_gpu::ShaderEntry {
                        byte_code: include_bytes!("shaders/bin/texture.vert.spv").to_vec(),
                        entry_point: "main".to_string(),
                    },
                    fragment_shader: monarch_gpu::ShaderEntry {
                        byte_code: include_bytes!("shaders/bin/texture.frag.spv").to_vec(),
                        entry_point: "main".to_string(),
                    },
                    bind_groups: vec![texture_bind_group_layout, uniform_bind_group_layout],
                    graphics_state: monarch_gpu::GraphicsStateDesc {
                        color_formats: vec![swapchain.image_format()],
                        depth_stencil_format: Some(monarch_gpu::ImageFormat::D32Float),
                        depth_test: Some(monarch_gpu::DepthTest {
                            compare: monarch_gpu::CompareOp::Less,
                            write: true,
                            bounds: None,
                            bias: None,
                            clamp: false,
                        }),
                        buffer_bindings: vec![monarch_gpu::BufferBinding {
                            stride: std::mem::size_of::<Vertex>() as _,
                            input_rate: monarch_gpu::InputRate::Vertex,
                            attributes: vec![
                                monarch_gpu::BufferAttributes {
                                    offset: offset_of!(Vertex, pos) as u32,
                                    format: monarch_gpu::ImageFormat::R32G32B32A32Float,
                                },
                                monarch_gpu::BufferAttributes {
                                    offset: offset_of!(Vertex, uv) as u32,
                                    format: monarch_gpu::ImageFormat::R32G32Float,
                                },
                            ],
                        }],
                        ..Default::default()
                    },
                })
                .expect("Failed to create shader");

            let cube_verts = make_cube(0.5); // AIDEV-NOTE: Increased size from 0.5 to 1.8 for visibility in clip space coordinates (-0.9 to 0.9)
            let vertex_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("cube vertex buffer".to_string()),
                    size: cube_verts.len() * std::mem::size_of::<Vertex>(),
                    usage: monarch_gpu::BufferUsage::Vertex,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                })
                .expect("Failed to create buffer");

            resource_manager
                .copy_slice_to_buffer(vertex_buffer, &cube_verts)
                .expect("Failed to copy slice to buffer");

            let uniform_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc {
                    debug_name: Some("uniform buffer".to_string()),
                    size: std::mem::size_of::<UniformBuffer>(),
                    usage: monarch_gpu::BufferUsage::Uniform,
                    location: monarch_gpu::MemoryLocation::CpuToGpu,
                })
                .expect("Failed to create uniform buffer");

            // AIDEV-NOTE: Asset path resolution for texture loading example - uses CARGO_MANIFEST_DIR for workspace compatibility
            let asset_path = format!("{}/examples/assets/crate.jpg", env!("CARGO_MANIFEST_DIR"));
            let image_obj = image::open(&asset_path).expect("Failed to open image");
            let image_rgba = image_obj.to_rgba8();
            let (image_width, image_height) = image_rgba.dimensions();
            let image_size = (std::mem::size_of::<u8>() as u32 * image_width * image_height * 4) as usize;
            let image_data = image_rgba.as_raw();

            if image_size <= 0 {
                panic!("Failed to load texture image!")
            }

            // AIDEV-NOTE: Using new ash-style chainable builder - no .build() needed!
            let texture = resource_manager
                .create_texture(&monarch_gpu::TextureDesc::default()
                    .debug_name("texture")  // &str -> Option<String> via Into
                    .format(monarch_gpu::ImageFormat::R8G8B8A8Unorm)
                    .usage(monarch_gpu::ImageUsage::Sampled | monarch_gpu::ImageUsage::TransferDst)
                    .dimensions([image_width, image_height, 1])
                    .mip_levels(1)
                    .sampler(Some(monarch_gpu::SamplerDesc::default())))
                .expect("Failed to create texture");

            let depth_texture = resource_manager
                .create_texture(&monarch_gpu::TextureDesc::default()
                    .debug_name("depth buffer")
                    .format(monarch_gpu::ImageFormat::D32Float)
                    .usage(monarch_gpu::ImageUsage::DepthStencil)
                    .dimensions([720, 480, 1])
                    .mip_levels(1))
                .expect("Failed to create depth texture");

            let staging = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc::default()
                    .debug_name("Staging Buffer")
                    .size(image_size as _)
                    .usage(monarch_gpu::BufferUsage::TransferSrc)
                    .location(monarch_gpu::MemoryLocation::CpuToGpu))
                .expect("Failed to create staging buffer");

            resource_manager
                .copy_slice_to_buffer(staging, &image_data)
                .expect("Failed to copy slice to buffer");

            let mut frame = dispatcher
                .begin_frame(monarch_gpu::BeginFrameDesc::default())
                .expect("Failed to begin frame");

            // AIDEV-NOTE: Add initial layout transition before upload (fixes VUID-vkCmdDraw-None-09600)
            // Image starts in UNDEFINED layout and needs to transition to TRANSFER_DST_OPTIMAL for upload
            frame
                .insert_barriers(&[monarch_gpu::BarrierDesc {
                    barrier_type: monarch_gpu::BarrierType::Image {
                        texture,
                        subresource_range: monarch_gpu::ImageSubresourceRange {
                            aspect_mask: monarch_gpu::ImageAspect::Color,
                            mip_range: None,
                            layer_range: None,
                        },
                        src_dispatcher: None,
                        dst_dispatcher: None,
                    },
                    src_dependency: None, // Initial transition from UNDEFINED
                    dst_dependency: Some(monarch_gpu::BarrierDependency::WriteTransfer),
                    semaphore: None,
                }])
                .expect("Failed to insert initial barriers");

            frame
                .upload_texture(&monarch_gpu::TextureUploadDesc {
                    texture,
                    buffer: staging,
                    regions: vec![monarch_gpu::TextureCopyRegion {
                        buffer_offset: 0,
                        buffer_row_length: 0,
                        buffer_image_height: 0,
                        image_subresource: monarch_gpu::ImageSubresourceLayers {
                            aspect_mask: monarch_gpu::ImageAspect::Color,
                            mip_level: 0,
                            layer_range: monarch_gpu::Range { first: 0, length: 1 },
                        },
                        image_extent: monarch_gpu::Extent3D {
                            width: image_width,
                            height: image_height,
                            depth: 1,
                        },
                        image_offset: monarch_gpu::Extent3D {
                            width: 0,
                            height: 0,
                            depth: 0,
                        },
                    }],
                })
                .expect("Failed to upload texture");

            frame
                .insert_barriers(&[monarch_gpu::BarrierDesc {
                    barrier_type: monarch_gpu::BarrierType::Image {
                        texture,
                        subresource_range: monarch_gpu::ImageSubresourceRange {
                            aspect_mask: monarch_gpu::ImageAspect::Color,
                            mip_range: None,
                            layer_range: None,
                        },
                        src_dispatcher: None,
                        dst_dispatcher: None,
                    },
                    src_dependency: Some(monarch_gpu::BarrierDependency::WriteTransfer),
                    dst_dependency: Some(monarch_gpu::BarrierDependency::ReadFragmentShaderSampledImageOrTexelUniform),
                    semaphore: None,
                }])
                .expect("Failed to insert barriers");

            frame.submit().expect("Failed to submit frame");

            let bind_group = resource_manager
                .create_bind_group(&monarch_gpu::BindGroupDesc {
                    layout: texture_bind_group_layout,
                    bindings: vec![monarch_gpu::Binding::CombinedImageSampler(texture)],
                })
                .expect("Failed to create texture bind group");

            let uniform_bind_group = resource_manager
                .create_bind_group(&monarch_gpu::BindGroupDesc {
                    layout: uniform_bind_group_layout,
                    bindings: vec![monarch_gpu::Binding::UniformBuffer(uniform_buffer)],
                })
                .expect("Failed to create uniform bind group");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                vertex_buffer,
                uniform_buffer,
                dispatcher,
                resource_manager,
                texture,
                depth_texture,
                bind_group,
                uniform_bind_group,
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

                // Calculate matrices for 3D transformation
                let time = self.frame as f32 * 0.016; // Approximate 60 FPS
                let model = Mat4::from_rotation_y(time * 0.5); // Rotate around Y axis
                let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, 3.0), Vec3::ZERO, Vec3::Y);
                let proj = Mat4::perspective_rh(45.0_f32.to_radians(), 720.0 / 480.0, 0.1, 100.0);
                let mvp = proj * view * model;

                // Update uniform buffer with new MVP matrix
                let uniform_data = UniformBuffer {
                    mvp_matrix: mvp.to_cols_array_2d(),
                };
                
                // Update uniform buffer with new MVP matrix
                state.resource_manager
                    .copy_slice_to_buffer(state.uniform_buffer, &[uniform_data])
                    .expect("Failed to update uniform buffer");

                let frame = state
                    .dispatcher
                    .begin_frame(monarch_gpu::BeginFrameDesc {
                        swapchain: Some(state.swapchain.clone()),
                    })
                    .expect("Failed to begin frame");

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
                        depth_stencil_attachment: Some(state.depth_texture),
                    })
                    .expect("Failed to begin rendering");

                pass_renderer
                    .draw(&monarch_gpu::DrawDesc::Graphics {
                        shader: state.shader,
                        triangles: 12,
                        vertex_offset: 0,
                        index_offset: 0,
                        vertex_buffer: Some(state.vertex_buffer),
                        index_buffer: None,
                        bind_groups: vec![state.bind_group, state.uniform_bind_group],
                    })
                    .expect("Failed to draw");

                frame.end_rendering(pass_renderer).expect("Failed to end rendering");
                frame.submit().expect("Failed to submit frame");
                
                // Request the next frame to continue the animation
                state._window.request_redraw();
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
