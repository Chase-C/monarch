//! Window, device, camera and frame plumbing shared by the grass examples.
use std::{collections::HashSet, time::Instant};

use glam::{Mat4, Vec3};
use monarch_gpu::{traits::*, *};
use raw_window_handle::HasDisplayHandle;
use winit::{
    event::{ElementState, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

#[path = "timing.rs"]
mod timing;

pub const FOV_Y_DEGREES: f32 = 55.0;

pub struct MeadowDesc<'a> {
    pub title: &'a str,
    pub application_name: &'a str,
    pub enable_validation: bool,
    pub mesh_shaders: bool,
}

/// Window, device and per-frame state common to every meadow variant.
pub struct Meadow<A: Api> {
    pub window: Window,
    pub resource_manager: A::ResourceManager,
    pub dispatcher: A::Dispatcher,
    pub swapchain: A::Swapchain,
    depth: Handle<Texture>,
    depth_initialized: bool,
    color_formats: [ImageFormat; 1],
    gpu_timing_supported: bool,
    stats: timing::FrameStats,
}

pub struct Frame<A: Api> {
    pub commands: A::CommandBuffer,
    image: Handle<Texture>,
    gpu_timing: Option<GpuTiming>,
    started: Instant,
}

impl<A: Api> Meadow<A> {
    pub fn new(
        event_loop: &ActiveEventLoop,
        desc: MeadowDesc,
    ) -> Self {
        let window = event_loop
            .create_window(
                Window::default_attributes()
                    .with_title(desc.title)
                    .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
                    .with_resizable(false),
            )
            .expect("Failed to create window");
        let instance = A::initialize(InstanceCreateDesc {
            application_name: desc.application_name,
            enable_validation: desc.enable_validation,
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
                    mesh_shaders: if desc.mesh_shaders {
                        ExtensionPreference::Required
                    } else {
                        DeviceExtensions::default().mesh_shaders
                    },
                },
            })
            .expect(if desc.mesh_shaders {
                "Failed to create device (requires VK_EXT_mesh_shader with task shaders)"
            } else {
                "Failed to create device"
            });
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
        window.request_redraw();
        Self {
            color_formats: [swapchain.image_format()],
            window,
            resource_manager,
            dispatcher,
            swapchain,
            depth,
            depth_initialized: false,
            gpu_timing_supported: true,
            stats: timing::FrameStats::new(),
        }
    }

    /// Creates a shader with the opaque, depth-tested, double-sided state the meadow pass uses.
    pub fn create_shader(
        &mut self,
        debug_name: &str,
        pipeline_type: PipelineType,
        stages: &[ShaderEntry],
    ) -> Handle<Shader> {
        self.resource_manager
            .create_shader(&ShaderDesc {
                debug_name: Some(debug_name),
                pipeline_type,
                stages,
                graphics_state: Some(GraphicsStateDesc {
                    color_formats: &self.color_formats,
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
            .unwrap_or_else(|error| panic!("Failed to create {debug_name} shader: {error}"))
    }

    /// Acquires a swapchain image, prepares depth and starts GPU timing when supported.
    pub fn begin_frame(&mut self) -> Frame<A> {
        let started = Instant::now();
        let mut commands = self
            .dispatcher
            .begin_command_buffer()
            .expect("Failed to begin commands");
        let gpu_timing = self.dispatcher.take_gpu_timing().expect("Failed to read GPU timing");
        let image = commands
            .bind_swapchain(&self.swapchain)
            .expect("Failed to acquire image");
        commands
            .insert_barriers(&[BarrierDesc {
                barrier_type: BarrierType::Image {
                    texture: self.depth,
                    old_layout: if self.depth_initialized {
                        ImageLayout::DepthStencilAttachment
                    } else {
                        ImageLayout::Undefined
                    },
                    new_layout: ImageLayout::DepthStencilAttachment,
                    queue_transfer: None,
                },
                src_stage: if self.depth_initialized {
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
        Frame {
            commands,
            image,
            gpu_timing,
            started,
        }
    }

    pub fn begin_pass<'c>(
        &self,
        frame: &'c mut Frame<A>,
        draw_count: u32,
    ) -> <A::CommandBuffer as CommandBuffer>::PassRenderer<'c> {
        frame
            .commands
            .begin_rendering(PassRendererDesc {
                draw_area: DrawArea {
                    draw_count,
                    ..Default::default()
                },
                color_attachments: &[ColorTarget {
                    texture: frame.image,
                    ..Default::default()
                }],
                depth_stencil_attachment: Some(DepthTarget {
                    texture: self.depth,
                    ..Default::default()
                }),
            })
            .expect("Failed to begin meadow pass")
    }

    /// Submits and presents the frame, then records statistics under `name`.
    pub fn end_frame(
        &mut self,
        frame: Frame<A>,
        name: &str,
    ) {
        self.dispatcher
            .submit_command_buffer(frame.commands)
            .expect("Failed to submit meadow");
        self.depth_initialized = true;
        self.stats
            .record(&self.window, name, frame.started.elapsed(), frame.gpu_timing);
        self.window.request_redraw();
    }
}

/// Camera and camera-derived vectors for one frame.
pub struct View {
    pub eye: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub time: f32,
    pub aspect: f32,
    pub view_projection: Mat4,
}

/// Terrain-following fly camera with a pausable wind clock.
pub struct FlyCamera {
    keys: HashSet<KeyCode>,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    last_frame: Instant,
    time: f32,
    paused: bool,
}

impl FlyCamera {
    pub fn new() -> Self {
        Self {
            keys: HashSet::new(),
            eye: Vec3::new(10.0, 3.8, 24.0),
            yaw: -0.35,
            pitch: -0.08,
            last_frame: Instant::now(),
            time: 0.0,
            paused: false,
        }
    }

    pub fn reset_clock(&mut self) {
        self.last_frame = Instant::now();
    }

    /// Handles focus, movement, Escape and Space. Returns newly pressed,
    /// non-repeated keys so examples can add their own toggles.
    pub fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: &WindowEvent,
    ) -> Option<KeyCode> {
        match event {
            WindowEvent::Focused(false) => self.keys.clear(),
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else {
                    return None;
                };
                if event.state != ElementState::Pressed {
                    self.keys.remove(&key);
                    return None;
                }
                self.keys.insert(key);
                if key == KeyCode::Escape {
                    event_loop.exit();
                }
                if !event.repeat {
                    if key == KeyCode::Space {
                        self.paused = !self.paused;
                    }
                    return Some(key);
                }
            },
            _ => (),
        }
        None
    }

    pub fn update(
        &mut self,
        extent: Extent2D<u32>,
    ) -> View {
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
        let aspect = extent.width as f32 / extent.height as f32;
        let mut projection = Mat4::perspective_rh(FOV_Y_DEGREES.to_radians(), aspect, 0.05, 180.0);
        projection.y_axis.y *= -1.0;
        View {
            eye: self.eye,
            forward,
            right,
            time: self.time,
            aspect,
            view_projection: projection * Mat4::look_to_rh(self.eye, forward, Vec3::Y),
        }
    }
}
