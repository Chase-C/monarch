use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use glam::{DVec3, Mat4, Vec3};
use monarch_gpu::{self as gpu, traits::*, types::PushData};
use winit::window::Window;

use crate::{
    Camera, Result,
    streaming::{DRAW_DISTANCE, Streamer},
    terrain::{Key, SIZE, World, chunk_at, origin},
};

#[derive(gpu::GpuState)]
struct TerrainGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Transfer | Present)]
    pub main: A::Dispatcher,
}

type Context = gpu::GpuContext<TerrainGpu<gpu::VulkanApi>>;

#[repr(C)]
#[derive(Clone, Copy)]
struct Push {
    matrix: [[f32; 4]; 4],
    offset: [f32; 4],
    brush: [f32; 4],
    vertices: u64,
    viewport: [f32; 2],
    eye: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<Push>() == 128);
const _: () = assert!(std::mem::offset_of!(Push, viewport) == 104);
const _: () = assert!(std::mem::offset_of!(Push, eye) == 112);

struct Mesh {
    buffer: gpu::Handle<gpu::Buffer>,
    address: u64,
    count: u32,
}

pub struct Renderer {
    ctx: Context,
    config: gpu::GpuConfig,
    terrain: gpu::Handle<gpu::Shader>,
    sky: gpu::Handle<gpu::Shader>,
    depth: gpu::Handle<gpu::Texture>,
    depth_initialized: bool,
    chunks: HashMap<Key, Option<Mesh>>,
    streamer: Streamer,
    pub window: Window,
}

impl Renderer {
    pub fn new(window: Window) -> Result<Self> {
        let config = gpu::GpuConfig {
            application_name: "Monarch terrain".into(),
            ..Default::default()
        };
        let size = window.inner_size();
        let mut ctx = gpu::initialize::<TerrainGpu<gpu::VulkanApi>>(
            &config,
            gpu::Extent2D {
                width: size.width,
                height: size.height,
            },
            &window,
        )?;
        let depth = create_depth(&mut ctx)?;
        let mut shader = |name, vertex, fragment, write| -> Result<_> {
            Ok(ctx.resource_manager.create_shader(&gpu::ShaderDesc {
                debug_name: Some(name),
                pipeline_type: gpu::PipelineType::Graphics,
                stages: &[
                    gpu::ShaderEntry {
                        stage: gpu::ShaderStage::Vertex,
                        byte_code: vertex,
                        entry_point: "main",
                    },
                    gpu::ShaderEntry {
                        stage: gpu::ShaderStage::Fragment,
                        byte_code: fragment,
                        entry_point: "main",
                    },
                ],
                graphics_state: Some(gpu::GraphicsStateDesc {
                    color_formats: &[ctx.swapchain.image_format()],
                    depth_stencil_format: Some(gpu::ImageFormat::D32Float),
                    depth_test: Some(gpu::DepthTest {
                        compare: gpu::CompareOp::LessOrEqual,
                        write,
                        ..Default::default()
                    }),
                    front_face: gpu::FrontFace::CounterClockwise,
                    enable_cull: false,
                    ..Default::default()
                }),
            })?)
        };
        let terrain = shader(
            "terrain",
            include_bytes!(concat!(env!("OUT_DIR"), "/terrain.vert.spv")).as_slice(),
            include_bytes!(concat!(env!("OUT_DIR"), "/terrain.frag.spv")).as_slice(),
            true,
        )?;
        let sky = shader(
            "sky",
            include_bytes!(concat!(env!("OUT_DIR"), "/sky.vert.spv")).as_slice(),
            include_bytes!(concat!(env!("OUT_DIR"), "/sky.frag.spv")).as_slice(),
            false,
        )?;
        Ok(Self {
            ctx,
            config,
            terrain,
            sky,
            depth,
            depth_initialized: false,
            chunks: HashMap::new(),
            streamer: Streamer::new()?,
            window,
        })
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn triangle_count(&self) -> u32 {
        self.chunks.values().flatten().map(|mesh| mesh.count / 3).sum()
    }

    pub fn pending_count(&self) -> usize {
        self.streamer.pending_count()
    }

    pub fn invalidate(
        &mut self,
        dirty: HashSet<Key>,
    ) {
        self.streamer.invalidate(dirty);
    }

    pub fn stream(
        &mut self,
        world: &World,
        eye: DVec3,
    ) -> Result<()> {
        for key in self.streamer.update_view(world, eye) {
            if let Some(Some(mesh)) = self.chunks.remove(&key) {
                self.ctx.resource_manager.destroy_buffer(mesh.buffer)?;
            }
        }
        self.streamer.dispatch(world)?;
        Ok(())
    }

    /// Collect before applying this frame's brush so sustained input can display
    /// completed revisions, then dispatch updated snapshots after applying it.
    pub fn collect_meshes(&mut self) -> Result<()> {
        let start = Instant::now();
        while let Some((key, vertices)) = self.streamer.poll() {
            let new_mesh = if vertices.is_empty() {
                None
            } else {
                let buffer = self.ctx.resource_manager.create_buffer(&gpu::BufferDesc {
                    debug_name: Some("terrain_chunk"),
                    size: std::mem::size_of_val(vertices.as_slice()),
                    usage: gpu::BufferUsage::Storage,
                    location: gpu::MemoryLocation::CpuToGpu,
                    ..Default::default()
                })?;
                self.ctx
                    .resource_manager
                    .copy_slice_to_buffer(gpu::SliceToBufferCopyDesc {
                        slice: &vertices,
                        buffer,
                        offset: 0,
                    })?;
                Some(Mesh {
                    buffer,
                    address: self.ctx.resource_manager.buffer_gpu_ptr(buffer)?,
                    count: vertices.len() as u32,
                })
            };
            if let Some(Some(old)) = self.chunks.insert(key, new_mesh) {
                // Monarch defers destruction until submitted work has retired.
                self.ctx.resource_manager.destroy_buffer(old.buffer)?;
            }
            if start.elapsed() >= Duration::from_millis(3) {
                break;
            }
        }
        Ok(())
    }

    pub fn resize(
        &mut self,
        width: u32,
        height: u32,
    ) -> Result<bool> {
        if width == 0 || height == 0 {
            return Ok(false);
        }
        self.ctx
            .recreate_swapchain(&self.config.swapchain, gpu::Extent2D { width, height })?;
        let new_depth = create_depth(&mut self.ctx)?;
        self.ctx.resource_manager.destroy_texture(self.depth)?;
        self.depth = new_depth;
        self.depth_initialized = false;
        Ok(true)
    }

    pub fn draw(
        &mut self,
        camera: &Camera,
        brush: Option<(DVec3, f64)>,
    ) -> Result<()> {
        let extent = self.ctx.swapchain.extent();
        let matrix = camera.matrix(extent.width as f32 / extent.height as f32);
        // Exact chunk-multiple offsets keep shared vertices bit-identical before
        // projection. Subtract the fractional camera offset once in the matrix.
        let render_origin = origin(chunk_at(camera.eye));
        let eye = (camera.eye - render_origin).as_vec3();
        let mut commands = self.ctx.state.main.begin_command_buffer()?;
        let image = commands.bind_swapchain(&self.ctx.swapchain)?;
        commands.insert_barriers(&[gpu::BarrierDesc {
            barrier_type: gpu::BarrierType::Image {
                texture: self.depth,
                old_layout: if self.depth_initialized {
                    gpu::ImageLayout::DepthStencilAttachment
                } else {
                    gpu::ImageLayout::Undefined
                },
                new_layout: gpu::ImageLayout::DepthStencilAttachment,
                queue_transfer: None,
            },
            src_stage: if self.depth_initialized {
                gpu::PipelineStage::FragmentTests
            } else {
                gpu::PipelineStage::empty()
            },
            dst_stage: gpu::PipelineStage::FragmentTests,
        }])?;
        {
            let mut pass = commands.begin_rendering(gpu::PassRendererDesc {
                draw_area: gpu::DrawArea {
                    draw_count: self.chunks.len() as u32 + 1,
                    ..Default::default()
                },
                color_attachments: &[gpu::ColorTarget {
                    texture: image,
                    ..Default::default()
                }],
                depth_stencil_attachment: Some(gpu::DepthTarget {
                    texture: self.depth,
                    ..Default::default()
                }),
            })?;
            let mut push = Push {
                matrix: matrix.inverse().to_cols_array_2d(),
                offset: [0.0; 4],
                brush: [0.0; 4],
                vertices: 0,
                viewport: [extent.width as f32, extent.height as f32],
                eye: eye.extend(0.0).to_array(),
            };
            pass.draw(&gpu::DrawDesc {
                shader: self.sky,
                push_data: Some(PushData::from(&push)),
                index_count: 3,
                ..Default::default()
            })?;
            push.matrix = (matrix * Mat4::from_translation(-eye)).to_cols_array_2d();
            push.brush = brush
                .map(|(p, r)| (p - camera.eye).as_vec3().extend(r as f32).to_array())
                .unwrap_or([0.0; 4]);
            for (key, mesh) in &self.chunks {
                let Some(mesh) = mesh else {
                    continue;
                };
                let offset = (origin(*key) - render_origin).as_vec3();
                if !visible(matrix, offset - eye) {
                    continue;
                }
                push.offset = offset.extend(DRAW_DISTANCE).to_array();
                push.vertices = mesh.address;
                pass.draw(&gpu::DrawDesc {
                    shader: self.terrain,
                    push_data: Some(PushData::from(&push)),
                    index_count: mesh.count,
                    ..Default::default()
                })?;
            }
        }
        self.ctx
            .state
            .main
            .submit_command_buffer(commands)
            .map_err(|err| -> Box<dyn std::error::Error> {
                match err {
                    gpu::SubmitError::Swapchain(err) => Box::new(err),
                    err => Box::new(err),
                }
            })?;
        self.depth_initialized = true;
        Ok(())
    }
}

fn visible(
    matrix: Mat4,
    offset: Vec3,
) -> bool {
    let nearest = offset.max(Vec3::ZERO) + (offset + Vec3::splat(SIZE as f32)).min(Vec3::ZERO);
    if nearest.length_squared() > DRAW_DISTANCE * DRAW_DISTANCE {
        return false;
    }
    let [x, y, z, w] = matrix.transpose().to_cols_array_2d().map(glam::Vec4::from_array);
    [w + x, w - x, w + y, w - y, z, w - z].iter().all(|plane| {
        let normal = plane.truncate();
        normal.dot(offset) + normal.max(Vec3::ZERO).element_sum() * SIZE as f32 + plane.w >= 0.0
    })
}

fn create_depth(ctx: &mut Context) -> Result<gpu::Handle<gpu::Texture>> {
    let extent = ctx.swapchain.extent();
    Ok(ctx.resource_manager.create_texture(&gpu::TextureDesc {
        debug_name: Some("terrain_depth"),
        dimensions: [extent.width, extent.height, 1],
        format: gpu::ImageFormat::D32Float,
        usage: gpu::ImageUsage::DepthStencilAttachment,
        ..Default::default()
    })?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_cameras_project_shared_chunk_vertices_identically() {
        let camera = Camera {
            eye: DVec3::new(1_000_000_003.7, -19.2, -1_000_000_007.3),
            yaw: 0.2,
            pitch: -0.1,
        };
        let key = chunk_at(camera.eye);
        let render_origin = origin(key);
        let eye = (camera.eye - render_origin).as_vec3();
        let matrix = camera.matrix(1.5) * Mat4::from_translation(-eye);
        for axis in 0..3 {
            let mut neighbor = key;
            neighbor[axis] += 1;
            let mut local = Vec3::splat(3.75);
            local[axis] = SIZE as f32;
            let a = matrix * local.extend(1.0);
            local[axis] = 0.0;
            let b = matrix * (local + (origin(neighbor) - render_origin).as_vec3()).extend(1.0);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn culling_keeps_intersecting_chunks_and_rejects_behind_and_distant_chunks() {
        let camera = Camera {
            eye: DVec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
        };
        let matrix = camera.matrix(16.0 / 9.0);
        assert!(visible(matrix, Vec3::new(-8.0, -8.0, -40.0)));
        assert!(visible(matrix, Vec3::new(-8.0, -8.0, -8.0)));
        assert!(!visible(matrix, Vec3::new(-8.0, -8.0, 20.0)));
        assert!(!visible(matrix, Vec3::new(200.0, -8.0, -40.0)));
        assert!(!visible(matrix, Vec3::new(-8.0, -8.0, -300.0)));
    }
}
