//! Wind-swept silvergrass meadow. See grass.md for shader compilation and controls.
#[path = "support/meadow.rs"]
mod meadow;

use meadow::{FlyCamera, Meadow, MeadowDesc};
use monarch_gpu::{traits::*, types::PushData, *};
use winit::{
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
}

// (kind, vertex count): sky triangle, 100x100 terrain quads, 320x320 blades of 42 vertices.
const BATCHES: [(f32, u32); 3] = [(0.0, 3), (1.0, 100 * 100 * 6), (2.0, 320 * 320 * 42)];
// The backend's implicit sequential index buffer holds 262,144 indices. Batches offset
// vertex IDs while reusing that buffer from index zero; a multiple of 6 and 42 keeps
// quads and blades whole.
const BATCH_VERTICES: u32 = 252_000;
const DRAW_COUNT: u32 = {
    let mut count = 0;
    let mut i = 0;
    while i < BATCHES.len() {
        count += BATCHES[i].1.div_ceil(BATCH_VERTICES);
        i += 1;
    }
    count
};

struct State<A: Api> {
    meadow: Meadow<A>,
    shader: Handle<Shader>,
}

struct App<A: Api> {
    state: Option<State<A>>,
    camera: FlyCamera,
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
                title: "Monarch — Wind-swept meadow | WASD move · arrows look · Q/E height · Space wind",
                application_name: "Monarch grass",
                enable_validation: std::env::args().any(|arg| arg == "--validation"),
                mesh_shaders: false,
            },
        );
        let shader = meadow.create_shader(
            "meadow",
            PipelineType::Graphics,
            &[
                ShaderEntry {
                    stage: ShaderStage::Vertex,
                    byte_code: include_bytes!("shaders/bin/grass.vert.spv"),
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
        self.state = Some(State { meadow, shader });
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _: WindowId,
        event: WindowEvent,
    ) {
        self.camera.window_event(event_loop, &event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                let state = self.state.as_mut().unwrap();
                let view = self.camera.update(state.meadow.swapchain.extent());
                let mut scene = Scene {
                    view_projection: view.view_projection.to_cols_array_2d(),
                    eye_time: view.eye.extend(view.time).to_array(),
                    forward_aspect: view.forward.extend(view.aspect).to_array(),
                    right_kind: view.right.extend(0.0).to_array(),
                };
                let mut frame = state.meadow.begin_frame();
                let mut pass = state.meadow.begin_pass(&mut frame, DRAW_COUNT);
                for (kind, vertices) in BATCHES {
                    scene.right_kind[3] = kind;
                    for offset in (0..vertices).step_by(BATCH_VERTICES as usize) {
                        pass.draw(&DrawDesc {
                            shader: state.shader,
                            push_data: Some(PushData::from(&scene)),
                            vertex_offset: offset,
                            index_count: (vertices - offset).min(BATCH_VERTICES),
                            ..Default::default()
                        })
                        .expect("Failed to draw meadow");
                    }
                }
                drop(pass);
                state.meadow.end_frame(frame, "Monarch grass (vertex)");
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
    })?;
    Ok(())
}
