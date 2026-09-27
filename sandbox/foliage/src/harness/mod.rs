mod app;
pub mod camera;
pub use app::run;
use camera::Camera;
use monarch_gpu::{traits::*, types::PushData, *};
use raw_window_handle::HasDisplayHandle;
use winit::window::Window;

use crate::{
    Result,
    scene::world::World,
    techniques::{Technique, TechniqueKind},
};

pub type Gpu = VulkanApi;
pub type Manager = <Gpu as Api>::ResourceManager;
pub type Commands = <Gpu as Api>::CommandBuffer;

pub struct Frame<'a> {
    pub world: &'a World,
    pub camera: &'a Camera,
    pub time: f32,
    pub culling: bool,
    pub forced_lod: Option<usize>,
    pub debug: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewUniform {
    pub view_projection: [[f32; 4]; 4],
    pub eye_time: [f32; 4],
    pub forward_aspect: [f32; 4],
    pub right_kind: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<ViewUniform>() == 112);

impl Frame<'_> {
    pub fn uniform(
        &self,
        kind: f32,
    ) -> ViewUniform {
        ViewUniform {
            view_projection: self.camera.matrix().to_cols_array_2d(),
            eye_time: self.camera.eye.extend(self.time).to_array(),
            forward_aspect: self.camera.forward().extend(1280.0 / 720.0).to_array(),
            right_kind: self.camera.right().extend(kind).to_array(),
        }
    }
}

pub struct Targets {
    pub color: [ColorTarget; 1],
    pub depth: DepthTarget,
}

impl Targets {
    pub fn load(
        &self,
        draw_count: u32,
    ) -> PassRendererDesc<'_> {
        PassRendererDesc {
            draw_area: DrawArea {
                draw_count,
                ..Default::default()
            },
            color_attachments: &self.color,
            depth_stencil_attachment: Some(self.depth.clone()),
        }
    }
}

pub struct Harness {
    manager: Manager,
    dispatcher: <Gpu as Api>::Dispatcher,
    swapchain: <Gpu as Api>::Swapchain,
    background: Handle<Shader>,
    depth: Handle<Texture>,
    depth_initialized: bool,
    timestamps: bool,
    pub technique: Technique,
    pub window: Window,
}

impl Harness {
    pub fn new(
        window: Window,
        kind: TechniqueKind,
    ) -> Result<Self> {
        let instance = Gpu::initialize(InstanceCreateDesc {
            application_name: "Monarch foliage experiments",
            enable_validation: cfg!(debug_assertions),
            raw_display_handle: Some(window.display_handle()?.as_raw()),
            ..Default::default()
        })?;
        let surface = instance.create_surface(&window)?;
        let devices = instance.enumerate_devices(Some(&surface))?;
        let selected = devices.first().ok_or("No suitable GPU")?;
        let DeviceResources {
            mut resource_manager,
            dispatchers,
            ..
        } = instance.create_device(DeviceCreateDesc {
            device_id: selected.device_id,
            dispatcher_descs: &[DispatcherDesc {
                capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Present,
                ..Default::default()
            }],
            queue_families: Some(&selected.queue_families),
            extensions: kind.extensions(),
        })?;
        let dispatcher = dispatchers.into_iter().next().ok_or("No graphics dispatcher")?;
        let swapchain = instance.create_swapchain(
            SwapchainCreateDesc::new(resource_manager.clone(), surface)
                .with_image_count(3)
                .with_extent(Extent2D {
                    width: 1280,
                    height: 720,
                }),
        )?;
        let extent = swapchain.extent();
        if extent.width != 1280 || extent.height != 720 {
            return Err("This prototype requires a 1280x720 drawable".into());
        }
        let depth = resource_manager.create_texture(&TextureDesc {
            debug_name: Some("foliage_depth"),
            dimensions: [extent.width, extent.height, 1],
            format: ImageFormat::D32Float,
            usage: ImageUsage::DepthStencilAttachment,
            ..Default::default()
        })?;
        let background = resource_manager.create_shader(&ShaderDesc {
            debug_name: Some("foliage_background"),
            pipeline_type: PipelineType::Graphics,
            stages: &[
                ShaderEntry {
                    stage: ShaderStage::Vertex,
                    byte_code: include_bytes!("../../shaders/bin/harness/background.vert.spv"),
                    entry_point: "main",
                },
                ShaderEntry {
                    stage: ShaderStage::Fragment,
                    byte_code: include_bytes!("../../shaders/bin/shared/foliage.frag.spv"),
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
        })?;
        let technique = Technique::new(kind, &mut resource_manager, swapchain.image_format())?;
        log::info!("Technique: {}", technique.name());
        Ok(Self {
            manager: resource_manager,
            dispatcher,
            swapchain,
            background,
            depth,
            depth_initialized: false,
            timestamps: true,
            technique,
            window,
        })
    }

    pub fn draw(
        &mut self,
        frame: &Frame<'_>,
    ) -> Result<Option<GpuTiming>> {
        self.technique.prepare(&mut self.manager, frame)?;
        let mut commands = self.dispatcher.begin_command_buffer()?;
        let timing = self.dispatcher.take_gpu_timing()?;
        let image = commands.bind_swapchain(&self.swapchain)?;
        commands.insert_barriers(&[BarrierDesc {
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
        }])?;
        if self.timestamps {
            match commands.begin_gpu_timing() {
                Ok(()) => (),
                Err(RecordError::TimestampsUnsupported) => {
                    log::warn!("GPU timestamps unsupported; displaying CPU metrics only");
                    self.timestamps = false;
                },
                Err(error) => return Err(error.into()),
            }
        }
        {
            let mut pass = commands.begin_rendering(PassRendererDesc {
                draw_area: DrawArea {
                    draw_count: 2,
                    ..Default::default()
                },
                color_attachments: &[ColorTarget {
                    texture: image,
                    ..Default::default()
                }],
                depth_stencil_attachment: Some(DepthTarget {
                    texture: self.depth,
                    ..Default::default()
                }),
            })?;
            for (kind, count) in [(0.0, 3), (1.0, 60_000)] {
                pass.draw(&DrawDesc {
                    shader: self.background,
                    push_data: Some(PushData::from(&frame.uniform(kind))),
                    index_count: count,
                    ..Default::default()
                })?;
            }
        }
        // Dynamic rendering has no implicit inter-pass attachment dependency.
        commands.insert_barriers(&[
            BarrierDesc {
                barrier_type: BarrierType::Image {
                    texture: image,
                    old_layout: ImageLayout::ColorAttachment,
                    new_layout: ImageLayout::ColorAttachment,
                    queue_transfer: None,
                },
                src_stage: PipelineStage::ColorOut,
                dst_stage: PipelineStage::ColorOut,
            },
            BarrierDesc {
                barrier_type: BarrierType::Image {
                    texture: self.depth,
                    old_layout: ImageLayout::DepthStencilAttachment,
                    new_layout: ImageLayout::DepthStencilAttachment,
                    queue_transfer: None,
                },
                src_stage: PipelineStage::FragmentTests,
                dst_stage: PipelineStage::FragmentTests,
            },
        ])?;
        self.technique.record(
            &mut commands,
            Targets {
                color: [ColorTarget {
                    texture: image,
                    load_op: LoadOp::Load,
                    ..Default::default()
                }],
                depth: DepthTarget {
                    texture: self.depth,
                    load_op: LoadOp::Load,
                    ..Default::default()
                },
            },
            frame,
        )?;
        self.dispatcher.submit_command_buffer(commands)?;
        self.depth_initialized = true;
        Ok(timing)
    }
}
