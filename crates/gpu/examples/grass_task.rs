//! Task-shader meadow with patch culling and LOD. See grass_task.md.
#[path = "support/meadow.rs"]
mod meadow;

use meadow::{FlyCamera, Meadow, MeadowDesc};
use monarch_gpu::{traits::*, types::PushData, *};
use winit::{
    keyboard::KeyCode,
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId,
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

// (kind, workgroups): sky and terrain stay mesh-only; grass launches one task group per patch.
const BATCHES: [(f32, u32); 3] = [(0.0, 1), (1.0, 10_000 / 8), (2.0, 400)];

struct State<A: Api> {
    meadow: Meadow<A>,
    shader: Handle<Shader>,
    grass_shader: Handle<Shader>,
}

struct App<A: Api> {
    state: Option<State<A>>,
    camera: FlyCamera,
    culling: bool,
    forced_lod: i32,
    debug_lod: bool,
}

impl<A: Api> ApplicationHandler for App<A> {
    fn resumed(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) {
        if self.state.is_some() {
            return;
        }
        let mut meadow = Meadow::<A>::new(
            event_loop,
            MeadowDesc {
                title: "Monarch — Task meadow | C culling · L LOD · V colors · Space wind",
                application_name: "Monarch grass task",
                enable_validation: cfg!(debug_assertions),
                mesh_shaders: true,
            },
        );
        let shader = meadow.create_shader(
            "meadow_mesh",
            PipelineType::Mesh,
            &[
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
        );
        let grass_shader = meadow.create_shader(
            "meadow_task",
            PipelineType::Mesh,
            &[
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
        );
        self.camera.reset_clock();
        self.state = Some(State {
            meadow,
            shader,
            grass_shader,
        });
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _: WindowId,
        event: WindowEvent,
    ) {
        if let Some(key) = self.camera.window_event(event_loop, &event) {
            match key {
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
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                let state = self.state.as_mut().unwrap();
                let extent = state.meadow.swapchain.extent();
                let view = self.camera.update(extent);
                let mut scene = Scene {
                    view_projection: view.view_projection.to_cols_array_2d(),
                    eye_time: view.eye.extend(view.time).to_array(),
                    forward_aspect: view.forward.extend(view.aspect).to_array(),
                    right_kind: view.right.extend(0.0).to_array(),
                    lod: [
                        extent.height as f32 / (2.0 * (meadow::FOV_Y_DEGREES.to_radians() * 0.5).tan()),
                        self.forced_lod as f32,
                        u32::from(self.culling) as f32,
                        u32::from(self.debug_lod) as f32,
                    ],
                };
                let mut frame = state.meadow.begin_frame();
                let mut pass = state.meadow.begin_pass(&mut frame, BATCHES.len() as u32);
                for (kind, groups) in BATCHES {
                    scene.right_kind[3] = kind;
                    pass.draw_mesh(&MeshDrawDesc {
                        shader: if kind == 2.0 { state.grass_shader } else { state.shader },
                        push_data: Some(PushData::from(&scene)),
                        workgroups: [groups, 1, 1],
                    })
                    .expect("Failed to draw mesh meadow");
                }
                drop(pass);
                state.meadow.end_frame(frame, "Monarch grass (task)");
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
        camera: FlyCamera::new(),
        culling: true,
        forced_lod: -1,
        debug_lod: false,
    })?;
    Ok(())
}
