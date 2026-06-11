//! Sponza scene prototype - a sandbox for testing the monarch rendering stack.

mod camera;
mod input;
mod scene;

use std::time::Instant;

use log::{LevelFilter, info};
use winit::{
    event::{DeviceEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::{CursorGrabMode, Window},
};

use monarch_assets::{
    AssetManager, DecodeQueue, FileData, FileWatcher, GpuTexture, GpuTextureTeardown, GpuUploadBridge,
    GpuUploadContext, ImageDecodeBridge, upload_texture_from_pixels,
};
use monarch_gpu as gpu;
use monarch_gpu::traits::*;
use monarch_gpu::types::PushData;
use monarch_rendering::Material;

use camera::FlyCamera;
use input::InputState;
use scene::SceneData;

#[derive(gpu::GpuState)]
struct SponzaGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Transfer | Present)]
    pub main: A::Dispatcher,
}

const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

/// Push constants matching the shader layout.
///
/// Pointers: vertex buffer, camera data, model data.
/// Material: texture/sampler indices, base color factor, alpha cutoff.
#[repr(C)]
#[derive(Clone, Copy)]
struct PushConstants {
    vertex_buffer_ptr: u64,
    camera_ptr: u64,
    model_ptr: u64,
    texture_index: u32,
    sampler_index: u32,
    base_color_factor: [f32; 4],
    alpha_cutoff: f32,
    _padding: [f32; 3],
}

struct AppState<A: gpu::Api> {
    pub ctx: gpu::GpuContext<SponzaGpu<A>>,
    pub config: gpu::GpuConfig,
    pub rendering_paused: bool,
    pub material: Material,
    pub depth_texture: gpu::Handle<gpu::Texture>,
    pub camera_buffer: gpu::Handle<gpu::Buffer>,
    pub camera_gpu_ptr: u64,
    #[allow(dead_code)]
    pub default_texture: gpu::Handle<gpu::Texture>,
    pub default_texture_index: u32,
    pub sampler_index: u32,
    pub fly_camera: FlyCamera,
    pub input: InputState,
    pub last_frame_time: Instant,
    pub window: Window,
    pub asset_manager: AssetManager,
    pub file_watcher: FileWatcher,
    pub decode_ctx: (FileData, DecodeQueue),
    pub scene: SceneData,
}

struct App<A: gpu::Api> {
    pub state: Option<AppState<A>>,
    pub frame: u32,
}

impl<A: gpu::Api + 'static> winit::application::ApplicationHandler for App<A> {
    fn resumed(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
    ) {
        if self.state.is_some() {
            return;
        }

        let title = "SPONZA";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64))
            .with_resizable(true);

        let window = event_loop.create_window(window_attrs).unwrap();

        let config = gpu::GpuConfig {
            application_name: title.into(),
            ..Default::default()
        };
        let extent = gpu::Extent2D {
            width: WINDOW_WIDTH,
            height: WINDOW_HEIGHT,
        };
        let mut ctx = gpu::initialize::<SponzaGpu<A>>(&config, extent, &window).expect("Failed to initialize GPU");

        // The swapchain extent may be clamped below the requested window size;
        // the depth buffer must match it (mirrors resize_swapchain).
        let resolved = ctx.swapchain.extent();
        let depth_texture =
            create_depth_texture::<A>(&mut ctx.resource_manager, &ctx.state.main, resolved.width, resolved.height);

        // Create default white texture
        let default = upload_texture_from_pixels::<A>(
            &mut ctx.resource_manager,
            &ctx.state.main,
            &[255, 255, 255, 255],
            1,
            1,
            gpu::ImageFormat::R8G8B8A8Unorm,
            Some("default_white"),
        )
        .expect("Failed to create default texture");
        let default_texture = default.handle;
        let default_texture_index = default.bindless_index;

        // Create sampler
        let sampler = ctx
            .resource_manager
            .create_sampler(&gpu::SamplerDesc::linear_repeat())
            .expect("Failed to create sampler");
        let sampler_index = ctx
            .resource_manager
            .sampler_bindless_index(sampler)
            .expect("Failed to get sampler bindless index");

        // Initialize fly camera at a good viewing position for Sponza
        let mut fly_camera = FlyCamera::new(glam::Vec3::new(0.0, 2.0, 0.0));
        fly_camera.set_aspect_ratio(WINDOW_WIDTH, WINDOW_HEIGHT);

        // Create camera buffer (80 bytes matching GpuCamera layout)
        let (camera_buffer, camera_gpu_ptr) = fly_camera
            .camera
            .create_buffer(&mut ctx.resource_manager)
            .expect("Failed to create camera buffer");

        // Set up asset manager
        let mut asset_manager = AssetManager::new();
        asset_manager.register_bridge::<ImageDecodeBridge>();
        asset_manager.register_bridge::<GpuUploadBridge<A>>();

        let file_watcher = FileWatcher::new(&asset_manager);
        let decode_ctx = (FileData::new(), DecodeQueue::new());

        // Load scene
        let asset_path = format!("{}/assets/Sponza.gltf", env!("CARGO_MANIFEST_DIR"));
        let scene = scene::load_scene::<A>(&asset_path, &mut ctx.resource_manager, &asset_manager)
            .expect("Failed to load Sponza scene");

        // Create shader
        let shader = ctx
            .resource_manager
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
                    color_formats: &[ctx.swapchain.image_format()],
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

        let material = Material::from_pipeline(shader);

        self.state = Some(AppState {
            ctx,
            config,
            rendering_paused: false,
            material,
            depth_texture,
            camera_buffer,
            camera_gpu_ptr,
            default_texture,
            default_texture_index,
            sampler_index,
            fly_camera,
            input: InputState::new(),
            last_frame_time: Instant::now(),
            window,
            asset_manager,
            file_watcher,
            decode_ctx,
            scene,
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
            _ => {},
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
            },
            WindowEvent::KeyboardInput { event, .. } => {
                state.input.handle_keyboard(&event);

                // Release cursor on Escape
                if state.input.escape_pressed() {
                    state.input.release_cursor();
                    let _ = state.window.set_cursor_grab(CursorGrabMode::None);
                    state.window.set_cursor_visible(true);
                }
            },
            WindowEvent::MouseInput {
                button,
                state: btn_state,
                ..
            } => {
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
            },
            WindowEvent::Resized(new_size) => {
                state.fly_camera.set_aspect_ratio(new_size.width, new_size.height);
                let current = state.ctx.swapchain.extent();
                if state.rendering_paused || new_size.width != current.width || new_size.height != current.height {
                    resize_swapchain(state, new_size.width, new_size.height);
                }
            },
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
                        state.fly_camera.camera.position
                    );
                }

                // Run asset pipeline
                run_asset_pipeline(state);

                if !state.rendering_paused {
                    match render_frame(state) {
                        Ok(()) => {},
                        Err(gpu::SwapchainError::OutOfDate | gpu::SwapchainError::Suboptimal) => {
                            let size = state.window.inner_size();
                            resize_swapchain(state, size.width, size.height);
                        },
                        Err(err) => panic!("Failed to render frame: {err}"),
                    }
                }

                // While minimized the loop sleeps; resize_swapchain requests a
                // redraw when rendering resumes.
                if !state.rendering_paused {
                    state.window.request_redraw();
                }
            },
            _ => {},
        }
    }
}

fn create_depth_texture<A: gpu::Api>(
    resource_manager: &mut A::ResourceManager,
    dispatcher: &A::Dispatcher,
    width: u32,
    height: u32,
) -> gpu::Handle<gpu::Texture> {
    let depth_texture = resource_manager
        .create_texture(&gpu::TextureDesc {
            debug_name: Some("depth_buffer".to_string()),
            dimensions: [width, height, 1],
            format: gpu::ImageFormat::D32Float,
            usage: gpu::ImageUsage::DepthStencilAttachment,
            ..Default::default()
        })
        .expect("Failed to create depth texture");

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

    depth_texture
}

fn resize_swapchain<A: gpu::Api>(
    state: &mut AppState<A>,
    width: u32,
    height: u32,
) {
    let extent = gpu::Extent2D { width, height };
    match state.ctx.recreate_swapchain(&state.config.swapchain, extent) {
        Ok(()) => {
            // The swapchain extent is clamped to surface capabilities and may
            // differ from the requested size; the depth buffer must match it.
            let resolved = state.ctx.swapchain.extent();
            let old_depth = state.depth_texture;
            state.depth_texture = create_depth_texture::<A>(
                &mut state.ctx.resource_manager,
                &state.ctx.state.main,
                resolved.width,
                resolved.height,
            );
            state
                .ctx
                .resource_manager
                .destroy_texture(old_depth)
                .expect("Failed to destroy old depth texture");
            state.rendering_paused = false;
            state.window.request_redraw();
        },
        Err(gpu::GpuInitError::ZeroExtent) => {
            state.rendering_paused = true;
        },
        Err(err) => panic!("Failed to recreate swapchain: {err}"),
    }
}

fn run_asset_pipeline<A: gpu::Api + 'static>(state: &mut AppState<A>) {
    // Poll file watcher for new/changed files
    state.file_watcher.poll(&state.asset_manager, &mut state.decode_ctx.0);

    // Run image decode bridge
    state
        .asset_manager
        .run_bridge::<ImageDecodeBridge>(&mut state.decode_ctx);

    // Run GPU upload bridge.
    let mut gpu_ctx = GpuUploadContext::<A> {
        resource_manager: &mut state.ctx.resource_manager,
        dispatcher: &state.ctx.state.main,
    };
    state.asset_manager.run_bridge::<GpuUploadBridge<A>>(&mut gpu_ctx);

    // Teardown destroyed GPU textures
    state
        .asset_manager
        .run_teardown::<GpuTextureTeardown<A>>(&mut state.ctx.resource_manager);

    // Reap destroyed assets
    state.asset_manager.reap_destroyed();
}

fn render_frame<A: gpu::Api>(state: &mut AppState<A>) -> Result<(), gpu::SwapchainError> {
    // Update camera buffer
    state
        .fly_camera
        .camera
        .update_buffer(&state.ctx.resource_manager, state.camera_buffer)
        .expect("Failed to update camera buffer");

    let mut cmd = state
        .ctx
        .state
        .main
        .begin_command_buffer()
        .expect("Failed to begin command buffer");

    let swapchain_image = match cmd.bind_swapchain(&state.ctx.swapchain) {
        Ok(image) => image,
        Err(err) => {
            // A failed bind leaves the command buffer empty but valid; submit it
            // so the dispatcher gets its slot back (dropping it would leak the
            // slot and brick the dispatcher).
            state
                .ctx
                .state
                .main
                .submit_command_buffer(cmd)
                .expect("Failed to submit command buffer after bind_swapchain error");
            return Err(err);
        },
    };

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
        // Resolve texture: look up the GpuTexture from the asset manager
        let texture_index = mesh
            .material_index
            .and_then(|mi| state.scene.materials.get(mi))
            .and_then(|mat| mat.base_color_texture)
            .and_then(|ti| state.scene.texture_asset_ids.get(ti))
            .and_then(|&asset_id| state.asset_manager.get::<GpuTexture>(asset_id))
            .map(|gpu_tex| gpu_tex.bindless_index)
            .unwrap_or(state.default_texture_index);

        // Get material properties
        let material = mesh.material_index.and_then(|mi| state.scene.materials.get(mi));
        let base_color_factor = material
            .map(|mat| mat.base_color_factor)
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let alpha_cutoff = material.map(|mat| mat.alpha_cutoff).unwrap_or(0.0);

        let push_constants = PushConstants {
            vertex_buffer_ptr: mesh.vertex_gpu_ptr,
            camera_ptr: state.camera_gpu_ptr,
            model_ptr: mesh.model_gpu_ptr,
            texture_index,
            sampler_index: state.sampler_index,
            base_color_factor,
            alpha_cutoff,
            _padding: [0.0; 3],
        };

        pass_renderer
            .draw(&gpu::DrawDesc {
                shader: state.material.pipeline(),
                push_data: Some(PushData::from(&push_constants)),
                index_buffer: mesh.instance.mesh.index_buffer_handle(),
                index_count: mesh.instance.mesh.draw_count(),
                ..Default::default()
            })
            .expect("Failed to draw mesh");
    }

    cmd.end_rendering(pass_renderer).expect("Failed to end rendering");
    state
        .ctx
        .state
        .main
        .submit_command_buffer(cmd)
        .map_err(|err| match err {
            gpu::SubmitError::Swapchain(err) => err,
            err => panic!("Failed to submit command buffer: {err}"),
        })?;

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder().filter_level(LevelFilter::Debug).try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App::<gpu::VulkanApi> { state: None, frame: 0 };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
