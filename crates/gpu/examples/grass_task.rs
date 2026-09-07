//! Task-shader meadow with patch culling and LOD. See grass_task.md.
#[path = "support/timing.rs"]
mod timing;

use std::{collections::HashSet, time::Instant};

use glam::{Mat4, Vec3};
use monarch_gpu::{traits::*, types::PushData, *};
use raw_window_handle::HasDisplayHandle;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

// Matches the GLSL push block exactly; avoids updating shared buffers in flight.
#[repr(C)]
#[derive(Clone, Copy)]
struct Scene {
    view_projection: [[f32; 4]; 4],
    eye_time: [f32; 4],
    forward_aspect: [f32; 4],
    right_kind: [f32; 4],
    // Projection scale in pixels, forced LOD (-1 = auto), culling, debug colors.
    lod: [f32; 4],
}

struct State<A: Api> {
    swapchain: A::Swapchain,
    dispatcher: A::Dispatcher,
    shader: Handle<Shader>,
    grass_shader: Handle<Shader>,
    depth: Handle<Texture>,
    depth_initialized: bool,
    window: Window,
}

struct App<A: Api> {
    state: Option<State<A>>,
    keys: HashSet<KeyCode>,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    last_frame: Instant,
    time: f32,
    paused: bool,
    culling: bool,
    forced_lod: i32,
    debug_lod: bool,
    stats: timing::FrameStats,
    gpu_timing_supported: bool,
}

impl<A: Api> ApplicationHandler for App<A> {
    fn resumed(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) {
        if self.state.is_some() {
            return;
        }
        let title = "Monarch — Task meadow | C culling · L LOD · V colors · Space wind";
        let window = event_loop
            .create_window(
                Window::default_attributes()
                    .with_title(title)
                    .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
                    .with_resizable(false),
            )
            .expect("Failed to create window");
        let instance = A::initialize(InstanceCreateDesc {
            application_name: "Monarch grass task",
            enable_validation: cfg!(debug_assertions),
            raw_display_handle: Some(window.display_handle().unwrap().as_raw()),
            ..Default::default()
        })
        .expect("Failed to initialize GPU");
        let surface = instance.create_surface(&window).expect("Failed to create surface");
        let devices = instance
            .enumerate_devices(Some(&surface))
            .expect("Failed to enumerate devices");
        let selected = devices.first().expect("No suitable GPU");
        let DeviceResources {
            mut resource_manager,
            dispatchers,
            ..
        } = instance
            .create_device(DeviceCreateDesc {
                device_id: selected.device_id,
                dispatcher_descs: &[DispatcherDesc {
                    capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Present,
                    ..Default::default()
                }],
                queue_families: Some(&selected.queue_families),
                extensions: DeviceExtensions {
                    mesh_shaders: ExtensionPreference::Required,
                },
            })
            .expect("Failed to create device (grass_task requires meshShader and taskShader)");
        let dispatcher = dispatchers.into_iter().next().unwrap();
        let size = window.inner_size();
        let swapchain = instance
            .create_swapchain(
                SwapchainCreateDesc::new(resource_manager.clone(), surface)
                    .with_image_count(3)
                    .with_extent(Extent2D {
                        width: size.width,
                        height: size.height,
                    }),
            )
            .expect("Failed to create swapchain");
        let extent = swapchain.extent();
        let depth = resource_manager
            .create_texture(&TextureDesc {
                debug_name: Some("meadow_depth"),
                dimensions: [extent.width, extent.height, 1],
                format: ImageFormat::D32Float,
                usage: ImageUsage::DepthStencilAttachment,
                ..Default::default()
            })
            .expect("Failed to create depth texture");
        let shader = resource_manager
            .create_shader(&ShaderDesc {
                debug_name: Some("meadow_mesh"),
                pipeline_type: PipelineType::Mesh,
                stages: &[
                    ShaderEntry {
                        stage: ShaderStage::Mesh,
                        byte_code: include_bytes!("shaders/bin/grass_mesh.mesh.spv"),
                        entry_point: "main",
                    },
                    ShaderEntry {
                        stage: ShaderStage::Fragment,
                        byte_code: include_bytes!("shaders/bin/grass.frag.spv"),
                        entry_point: "main",
                    },
                ],
                graphics_state: Some(GraphicsStateDesc {
                    color_formats: &[swapchain.image_format()],
                    depth_stencil_format: Some(ImageFormat::D32Float),
                    depth_test: Some(DepthTest {
                        compare: CompareOp::LessOrEqual,
                        write: true,
                        ..Default::default()
                    }),
                    enable_cull: false,
                    ..Default::default()
                }),
            })
            .expect("Failed to create meadow shader");
        let grass_shader = resource_manager
            .create_shader(&ShaderDesc {
                debug_name: Some("meadow_task"),
                pipeline_type: PipelineType::Mesh,
                stages: &[
                    ShaderEntry {
                        stage: ShaderStage::Task,
                        byte_code: include_bytes!("shaders/bin/grass_task.task.spv"),
                        entry_point: "main",
                    },
                    ShaderEntry {
                        stage: ShaderStage::Mesh,
                        byte_code: include_bytes!("shaders/bin/grass_task.mesh.spv"),
                        entry_point: "main",
                    },
                    ShaderEntry {
                        stage: ShaderStage::Fragment,
                        byte_code: include_bytes!("shaders/bin/grass.frag.spv"),
                        entry_point: "main",
                    },
                ],
                graphics_state: Some(GraphicsStateDesc {
                    color_formats: &[swapchain.image_format()],
                    depth_stencil_format: Some(ImageFormat::D32Float),
                    depth_test: Some(DepthTest {
                        compare: CompareOp::LessOrEqual,
                        write: true,
                        ..Default::default()
                    }),
                    enable_cull: false,
                    ..Default::default()
                }),
            })
            .expect("Failed to create task meadow shader");
        window.request_redraw();
        self.last_frame = Instant::now();
        self.stats = timing::FrameStats::new();
        self.state = Some(State {
            swapchain,
            dispatcher,
            shader,
            grass_shader,
            depth,
            depth_initialized: false,
            window,
        });
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => self.keys.clear(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        self.keys.insert(key);
                        if key == KeyCode::Escape {
                            event_loop.exit();
                        }
                        if !event.repeat {
                            match key {
                                KeyCode::Space => self.paused = !self.paused,
                                KeyCode::KeyC => self.culling = !self.culling,
                                KeyCode::KeyL => self.forced_lod = (self.forced_lod + 2) % 4 - 1,
                                KeyCode::KeyV => self.debug_lod = !self.debug_lod,
                                _ => (),
                            }
                            if matches!(key, KeyCode::KeyC | KeyCode::KeyL | KeyCode::KeyV) {
                                log::info!(
                                    "Culling: {}, LOD: {} (-1 auto, 0 near, 1 mid, 2 far), colors: {}",
                                    self.culling,
                                    self.forced_lod,
                                    self.debug_lod
                                );
                            }
                        }
                    } else {
                        self.keys.remove(&key);
                    }
                }
            },
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;
                if !self.paused {
                    self.time += dt;
                }
                let axis = |positive, negative| {
                    i32::from(self.keys.contains(&positive)) as f32 - i32::from(self.keys.contains(&negative)) as f32
                };
                self.yaw += axis(KeyCode::ArrowRight, KeyCode::ArrowLeft) * dt;
                self.pitch = (self.pitch + axis(KeyCode::ArrowUp, KeyCode::ArrowDown) * dt).clamp(-1.2, 1.2);
                let forward = Vec3::new(
                    self.yaw.sin() * self.pitch.cos(),
                    self.pitch.sin(),
                    -self.yaw.cos() * self.pitch.cos(),
                );
                let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
                let movement = Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos()) * axis(KeyCode::KeyW, KeyCode::KeyS)
                    + right * axis(KeyCode::KeyD, KeyCode::KeyA)
                    + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
                let speed = if self.keys.contains(&KeyCode::ShiftLeft) {
                    12.0
                } else {
                    4.0
                };
                self.eye += movement.normalize_or_zero() * speed * dt;
                self.eye.x = self.eye.x.clamp(-44.0, 44.0);
                self.eye.z = self.eye.z.clamp(-44.0, 44.0);
                let ground = 1.3 * (self.eye.x * 0.085).sin() * (self.eye.z * 0.075).cos()
                    + 0.45 * (self.eye.z * 0.19 + self.eye.x * 0.11).sin();
                self.eye.y = self.eye.y.clamp(ground + 1.1, 20.0);
                let state = self.state.as_mut().unwrap();
                let extent = state.swapchain.extent();
                let aspect = extent.width as f32 / extent.height as f32;
                let mut projection = Mat4::perspective_rh(55_f32.to_radians(), aspect, 0.05, 180.0);
                projection.y_axis.y *= -1.0;
                let mut scene = Scene {
                    view_projection: (projection * Mat4::look_to_rh(self.eye, forward, Vec3::Y)).to_cols_array_2d(),
                    eye_time: self.eye.extend(self.time).to_array(),
                    forward_aspect: forward.extend(aspect).to_array(),
                    right_kind: right.extend(0.0).to_array(),
                    lod: [
                        extent.height as f32 / (2.0 * (55_f32.to_radians() * 0.5).tan()),
                        self.forced_lod as f32,
                        u32::from(self.culling) as f32,
                        u32::from(self.debug_lod) as f32,
                    ],
                };
                let mut commands = state
                    .dispatcher
                    .begin_command_buffer()
                    .expect("Failed to begin commands");
                let gpu_timing = state.dispatcher.take_gpu_timing().expect("Failed to read GPU timing");
                let image = commands
                    .bind_swapchain(&state.swapchain)
                    .expect("Failed to acquire image");
                commands
                    .insert_barriers(&[BarrierDesc {
                        barrier_type: BarrierType::Image {
                            texture: state.depth,
                            old_layout: if state.depth_initialized {
                                ImageLayout::DepthStencilAttachment
                            } else {
                                ImageLayout::Undefined
                            },
                            new_layout: ImageLayout::DepthStencilAttachment,
                            queue_transfer: None,
                        },
                        src_stage: if state.depth_initialized {
                            PipelineStage::FragmentTests
                        } else {
                            PipelineStage::empty()
                        },
                        dst_stage: PipelineStage::FragmentTests,
                    }])
                    .expect("Failed to synchronize depth");
                if self.gpu_timing_supported {
                    match commands.begin_gpu_timing() {
                        Ok(()) => (),
                        Err(RecordError::TimestampsUnsupported) => {
                            log::warn!("GPU timestamps unsupported; displaying CPU metrics only");
                            self.gpu_timing_supported = false;
                        },
                        Err(error) => panic!("Failed to begin GPU timing: {error}"),
                    }
                }
                let mut pass = commands
                    .begin_rendering(PassRendererDesc {
                        draw_area: DrawArea {
                            draw_count: 3,
                            ..Default::default()
                        },
                        color_attachments: &[ColorTarget {
                            texture: image,
                            ..Default::default()
                        }],
                        depth_stencil_attachment: Some(DepthTarget {
                            texture: state.depth,
                            ..Default::default()
                        }),
                    })
                    .expect("Failed to begin meadow pass");
                // Sky and terrain stay mesh-only; grass launches one task group per patch.
                for (kind, groups) in [(0.0, 1), (1.0, 10_000 / 8), (2.0, 400)] {
                    scene.right_kind[3] = kind;
                    pass.draw_mesh(&MeshDrawDesc {
                        shader: if kind == 2.0 { state.grass_shader } else { state.shader },
                        push_data: Some(PushData::from(&scene)),
                        workgroups: [groups, 1, 1],
                    })
                    .expect("Failed to draw mesh meadow");
                }
                drop(pass);
                state
                    .dispatcher
                    .submit_command_buffer(commands)
                    .expect("Failed to submit meadow");
                state.depth_initialized = true;
                self.stats
                    .record(&state.window, "Monarch grass (task)", now.elapsed(), gpu_timing);
                state.window.request_redraw();
            },
            _ => (),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder().filter_level(log::LevelFilter::Info).try_init()?;
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.run_app(&mut App::<VulkanApi> {
        state: None,
        keys: HashSet::new(),
        eye: Vec3::new(10.0, 3.8, 24.0),
        yaw: -0.35,
        pitch: -0.08,
        last_frame: Instant::now(),
        time: 0.0,
        paused: false,
        culling: true,
        forced_lod: -1,
        debug_lod: false,
        stats: timing::FrameStats::new(),
        gpu_timing_supported: true,
    })?;
    Ok(())
}
