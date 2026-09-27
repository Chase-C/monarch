//! Mesh-shader silvergrass meadow. See grass_mesh.md for compilation and controls.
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

// (kind, workgroups): sky, eight terrain cells per group, eight grass blades per group.
const BATCHES: [(f32, u32); 3] = [(0.0, 1), (1.0, 10_000 / 8), (2.0, 102_400 / 8)];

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
                title: "Monarch — Mesh-shader meadow | WASD move · arrows look · Q/E height · Space wind",
                application_name: "Monarch grass mesh",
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
                let mut pass = state.meadow.begin_pass(&mut frame, BATCHES.len() as u32);
                for (kind, groups) in BATCHES {
                    scene.right_kind[3] = kind;
                    pass.draw_mesh(&MeshDrawDesc {
                        shader: state.shader,
                        push_data: Some(PushData::from(&scene)),
                        workgroups: [groups, 1, 1],
                    })
                    .expect("Failed to draw mesh meadow");
                }
                drop(pass);
                state.meadow.end_frame(frame, "Monarch grass (mesh)");
            },
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Scene;

    #[test]
    fn push_block_preserves_fragment_prefix_and_fits_limit() {
        assert_eq!(std::mem::size_of::<Scene>(), 112);
        assert_eq!(std::mem::offset_of!(Scene, right_kind), 96);
    }

    #[test]
    fn mesh_work_mapping_covers_each_vertex_and_stays_inside_patches() {
        for subgroup_size in [1usize, 2, 4, 8, 16, 32, 64, 128] {
            let mut writes = [0; 128];
            for batch in (0..8).step_by(subgroup_size) {
                for lane in 0..32 {
                    for i in (lane..64).step_by(32) {
                        let blade = i / 8;
                        let source = blade % subgroup_size;
                        if blade >= batch && blade < batch + subgroup_size {
                            assert_eq!(batch + source, blade);
                            assert!(source < subgroup_size.min(32));
                            writes[i * 2] += 1;
                            writes[i * 2 + 1] += 1;
                        }
                    }
                }
            }
            assert!(writes.iter().all(|&count| count == 1));
        }
        for p in 0..112 {
            let base = (p / 14) * 16 + ((p % 14) / 2) * 2;
            let triangle = if p % 2 == 0 {
                [base, base + 1, base + 2]
            } else {
                [base + 2, base + 1, base + 3]
            };
            for v in triangle {
                assert!(v < 128);
                assert_eq!(v / 16, p / 14);
            }
        }
        for first in (0..102_400).step_by(8) {
            assert_eq!(first / 256, (first + 7) / 256);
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
