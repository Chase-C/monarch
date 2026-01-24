use log::{LevelFilter, debug, info};

use monarch_gpu::traits::*;
use monarch_gpu::types::PushData;

use glam::{Mat4, Vec3};
use raw_window_handle::HasDisplayHandle;
use smallvec::SmallVec;
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

// Push constants structure matching the shader
#[repr(C)]
#[derive(Clone, Copy)]
struct TexturePushConstants {
    vertex_buffer_ptr: u64,
    mvp_buffer_ptr: u64,
    texture_index: u32,
    sampler_index: u32,
}

// Vertex structure matching the shader (32 bytes per vertex)
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 4],
    uv: [f32; 2],
    _padding: [f32; 2],
}

// MVP matrix buffer structure
#[repr(C)]
#[derive(Clone, Copy)]
struct MvpBuffer {
    mvp_matrix: [[f32; 4]; 4],
}

fn make_cube(size: f32) -> Vec<Vertex> {
    let half = size / 2.0;

    // Generate vertices with proper UV coordinates for each face
    vec![
        // Front face (z = +half)
        Vertex { pos: [-half, -half, half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, half, 1.0], uv: [1.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, half, 1.0], uv: [0.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, -half, half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },

        // Right face (x = +half)
        Vertex { pos: [half, -half, half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, -half, 1.0], uv: [1.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, half, 1.0], uv: [0.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },

        // Back face (z = -half)
        Vertex { pos: [half, -half, -half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, -half, -half, 1.0], uv: [1.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, -half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, -half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, -half, 1.0], uv: [0.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, -half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },

        // Left face (x = -half)
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, -half, half, 1.0], uv: [1.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, -half, 1.0], uv: [0.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },

        // Top face (y = +half)
        Vertex { pos: [-half, half, half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, half, 1.0], uv: [1.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, half, -half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, -half, 1.0], uv: [0.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, half, half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },

        // Bottom face (y = -half)
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, -half, 1.0], uv: [1.0, 1.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [half, -half, half, 1.0], uv: [1.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, -half, half, 1.0], uv: [0.0, 0.0], _padding: [0.0, 0.0] },
        Vertex { pos: [-half, -half, -half, 1.0], uv: [0.0, 1.0], _padding: [0.0, 0.0] },
    ]
}

struct AppState<A: monarch_gpu::Api> {
    pub swapchain: A::Swapchain,
    pub dispatcher: A::Dispatcher,
    pub resource_manager: A::ResourceManager,
    pub shader: monarch_gpu::Handle<monarch_gpu::Shader>,
    pub depth_texture: monarch_gpu::Handle<monarch_gpu::Texture>,
    pub vertex_gpu_ptr: u64,
    pub mvp_buffer: monarch_gpu::Handle<monarch_gpu::Buffer>,
    pub mvp_gpu_ptr: u64,
    pub texture_index: u32,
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
            let renderer = A::initialize(
                monarch_gpu::RendererCreateDesc::default()
                    .application_name(title)
                    .application_version(1)
                    .raw_display_handle(Some(window.display_handle().unwrap().as_raw())))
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
                .create_device(monarch_gpu::DeviceCreateDesc::default()
                    .device_id(device_id.unwrap())
                    .dispatcher_descs(&[
                        monarch_gpu::DispatcherDesc::default()
                            .capabilities(monarch_gpu::DispatchCapabilities::Graphics
                                | monarch_gpu::DispatchCapabilities::Present
                                | monarch_gpu::DispatchCapabilities::Transfer)
                            .priority(monarch_gpu::Priority::Medium)
                    ])
                    .extensions(monarch_gpu::DeviceExtensions::default()))
                .expect("Failed to create device");

            let dispatcher = dispatchers.into_iter().next().unwrap();

            let swapchain = renderer
                .create_swapchain(monarch_gpu::SwapchainCreateDesc::new(resource_manager.clone(), surface.clone())
                    .image_count(4)
                    .extent(monarch_gpu::Extent2D { width: 720, height: 480 }))
                .expect("Failed to create swapchain");

            // Create depth texture
            let depth_texture = resource_manager
                .create_texture(&monarch_gpu::TextureDesc::default()
                    .debug_name("depth_buffer")
                    .dimensions([720, 480, 1])
                    .format(monarch_gpu::ImageFormat::D32Float)
                    .usage(monarch_gpu::ImageUsage::DepthStencilAttachment))
                .expect("Failed to create depth texture");

            // Create vertex buffer
            let cube_verts = make_cube(0.5);
            let vertex_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc::default()
                    .debug_name("cube_vertices")
                    .size(cube_verts.len() * std::mem::size_of::<Vertex>())
                    .usage(monarch_gpu::BufferUsage::Storage)
                    .location(monarch_gpu::MemoryLocation::CpuToGpu))
                .expect("Failed to create vertex buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: &cube_verts,
                    buffer: vertex_buffer,
                    offset: 0,
                })
                .expect("Failed to copy vertex data");

            let vertex_gpu_ptr = resource_manager
                .buffer_gpu_ptr(vertex_buffer)
                .expect("Failed to get vertex buffer GPU pointer");

            // Create MVP buffer
            let mvp_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc::default()
                    .debug_name("MVP Buffer")
                    .size(std::mem::size_of::<MvpBuffer>())
                    .usage(monarch_gpu::BufferUsage::Storage)
                    .location(monarch_gpu::MemoryLocation::CpuToGpu))
                .expect("Failed to create MVP buffer");

            let mvp_gpu_ptr = resource_manager
                .buffer_gpu_ptr(mvp_buffer)
                .expect("Failed to get MVP buffer GPU pointer");

            // Load texture from file
            let asset_path = format!("{}/examples/assets/crate.jpg", env!("CARGO_MANIFEST_DIR"));
            let image_obj = image::open(&asset_path).expect("Failed to open image");
            let image_rgba = image_obj.to_rgba8();
            let (image_width, image_height) = image_rgba.dimensions();
            let image_data = image_rgba.as_raw();

            // Create texture
            let texture = resource_manager
                .create_texture(&monarch_gpu::TextureDesc::default()
                    .debug_name("crate_texture")
                    .dimensions([image_width, image_height, 1])
                    .format(monarch_gpu::ImageFormat::R8G8B8A8Unorm)
                    .usage(monarch_gpu::ImageUsage::Sampled
                        | monarch_gpu::ImageUsage::TransferDst
                        | monarch_gpu::ImageUsage::Storage
                    ))
                .expect("Failed to create texture");

            // Create staging buffer for texture upload
            let staging_buffer = resource_manager
                .create_buffer(&monarch_gpu::BufferDesc::default()
                    .debug_name("texture_staging")
                    .size(image_data.len())
                    .usage(monarch_gpu::BufferUsage::TransferSrc)
                    .location(monarch_gpu::MemoryLocation::CpuToGpu))
                .expect("Failed to create staging buffer");

            resource_manager
                .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                    slice: image_data,
                    buffer: staging_buffer,
                    offset: 0,
                })
                .expect("Failed to copy texture data to staging buffer");

            // Upload texture via command buffer
            let mut command_buffer = dispatcher
                .begin_command_buffer()
                .expect("Failed to begin command buffer");

            command_buffer.insert_barriers(&[
                monarch_gpu::types::BarrierDesc {
                    barrier_type: monarch_gpu::types::BarrierType::Image {
                        texture,
                        old_layout: monarch_gpu::types::ImageLayout::Undefined,
                        new_layout: monarch_gpu::types::ImageLayout::TransferDst,
                        queue_transfer: None,
                    },
                    src_stage: monarch_gpu::types::PipelineStage::empty(),
                    dst_stage: monarch_gpu::types::PipelineStage::Transfer,
                },
                monarch_gpu::types::BarrierDesc {
                    barrier_type: monarch_gpu::types::BarrierType::Image {
                        texture: depth_texture,
                        old_layout: monarch_gpu::types::ImageLayout::Undefined,
                        new_layout: monarch_gpu::types::ImageLayout::DepthStencilAttachment,
                        queue_transfer: None,
                    },
                    src_stage: monarch_gpu::types::PipelineStage::empty(),
                    dst_stage: monarch_gpu::types::PipelineStage::FragmentTests,
                },
            ]).expect("Failed to insert image layout barrier");

            command_buffer
                .copy_texture(&monarch_gpu::TextureCopyDesc::default()
                    .direction(monarch_gpu::TextureCopyDirection::BufferToTexture)
                    .texture(texture)
                    .buffer(staging_buffer)
                    .regions(&[monarch_gpu::TextureCopyRegion::default()
                        .buffer_offset(0)
                        .image_subresource(monarch_gpu::ImageSubresourceLayers::default())
                        .image_extent(monarch_gpu::Extent3D {
                            width: image_width,
                            height: image_height,
                            depth: 1,
                        })]))
                .expect("Failed to copy texture");

            command_buffer.insert_barriers(&[monarch_gpu::types::BarrierDesc {
                barrier_type: monarch_gpu::types::BarrierType::Image {
                    texture,
                    old_layout: monarch_gpu::types::ImageLayout::TransferDst,
                    new_layout: monarch_gpu::types::ImageLayout::General,
                    queue_transfer: None,
                },
                src_stage: monarch_gpu::types::PipelineStage::Transfer,
                dst_stage: monarch_gpu::types::PipelineStage::FragmentShader,
            }]).expect("Failed to insert image layout barrier");

            dispatcher
                .submit_command_buffer(command_buffer)
                .expect("Failed to submit texture upload");

            // Get bindless index for the texture
            let texture_index = resource_manager
                .texture_bindless_index(texture)
                .expect("Failed to get texture bindless index");

            info!("Texture bindless index: {}", texture_index);

            // Create graphics shader (bindless)
            let shader = resource_manager
                .create_shader(&monarch_gpu::ShaderDesc::default()
                    .debug_name("texture_shader".to_string())
                    .pipeline_type(monarch_gpu::PipelineType::Graphics)
                    .stages(&[
                        monarch_gpu::ShaderEntry::default()
                            .stage(monarch_gpu::ShaderStage::Vertex)
                            .byte_code(include_bytes!("shaders/bin/texture.vert.spv")),
                        monarch_gpu::ShaderEntry::default()
                            .stage(monarch_gpu::ShaderStage::Fragment)
                            .byte_code(include_bytes!("shaders/bin/texture.frag.spv")),
                    ])
                    .graphics_state(monarch_gpu::GraphicsStateDesc::default()
                        .color_formats(&[swapchain.image_format()])
                        .depth_stencil_format(monarch_gpu::ImageFormat::D32Float)
                        .depth_test(monarch_gpu::DepthTest::default()
                            .compare(monarch_gpu::CompareOp::LessOrEqual)
                            .write(true))
                        .enable_cull(true)))
                .expect("Failed to create shader");

            self.state = Some(AppState::<A> {
                swapchain,
                shader,
                depth_texture,
                vertex_gpu_ptr,
                mvp_buffer,
                mvp_gpu_ptr,
                texture_index,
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

                // Calculate matrices for 3D transformation
                let time = self.frame as f32 * 0.016;
                let model = Mat4::from_rotation_y(time * 0.5);
                let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, 3.0), Vec3::ZERO, Vec3::Y);
                let proj = Mat4::perspective_rh(45.0_f32.to_radians(), 720.0 / 480.0, 0.1, 100.0);
                let mvp = proj * view * model;

                // Update MVP buffer with new MVP matrix
                let mvp_data = MvpBuffer {
                    mvp_matrix: mvp.to_cols_array_2d(),
                };

                state.resource_manager
                    .copy_slice_to_buffer(monarch_gpu::SliceToBufferCopyDesc {
                        slice: std::slice::from_ref(&mvp_data),
                        buffer: state.mvp_buffer,
                        offset: 0,
                    })
                    .expect("Failed to update MVP buffer");

                let mut command_buffer = state.dispatcher
                    .begin_command_buffer()
                    .expect("Failed to begin command buffer");

                let swapchain_image = command_buffer
                    .bind_swapchain(&state.swapchain)
                    .expect("Failed to bind swapchain image");

                // Push constants for bindless access
                let push_constants = TexturePushConstants {
                    vertex_buffer_ptr: state.vertex_gpu_ptr,
                    mvp_buffer_ptr: state.mvp_gpu_ptr,
                    texture_index: state.texture_index,
                    sampler_index: 0, // LinearRepeat sampler (index 0 in default samplers)
                };

                let push_data = PushData {
                    bytes: SmallVec::from_slice(unsafe {
                        std::slice::from_raw_parts(
                            &push_constants as *const _ as *const u8,
                            std::mem::size_of::<TexturePushConstants>(),
                        )
                    }),
                };

                let pass_renderer = command_buffer
                    .begin_rendering(monarch_gpu::PassRendererDesc::default()
                        .draw_area(monarch_gpu::DrawArea::default().draw_count(1))
                        .color_attachments(&[swapchain_image])
                        .depth_stencil_attachment(Some(state.depth_texture)))
                    .expect("Failed to begin rendering");

                // Draw the textured cube (36 vertices = 12 triangles)
                pass_renderer
                    .draw(&monarch_gpu::DrawDesc {
                        shader: state.shader,
                        push_data: Some(push_data),
                        index_count: 36,
                        ..Default::default()
                    })
                    .expect("Failed to draw");

                command_buffer.end_rendering(pass_renderer).expect("Failed to end rendering");
                state.dispatcher.submit_command_buffer(command_buffer).expect("Failed to submit command buffer");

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
