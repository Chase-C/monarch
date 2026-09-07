use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

use super::{Frame, Harness, camera::Camera};
use crate::{
    Result,
    scene::world::{BrushKind, World},
    techniques::TechniqueKind,
};
struct App {
    renderer: Option<Harness>,
    technique: TechniqueKind,
    world: World,
    camera: Camera,
    keys: HashSet<KeyCode>,
    last_frame: Instant,
    time: f32,
    paused: bool,
    culling: bool,
    forced_lod: Option<usize>,
    debug: bool,
    stats_since: Instant,
    frames: u32,
    cpu_time: Duration,
    gpu_time: Duration,
    gpu_samples: u32,
}

impl App {
    fn new(technique: TechniqueKind) -> Self {
        let world = World::new();
        Self {
            renderer: None,
            world,
            technique,
            camera: Camera::new(),
            keys: HashSet::new(),
            last_frame: Instant::now(),
            time: 0.0,
            paused: false,
            culling: true,
            forced_lod: None,
            debug: false,
            stats_since: Instant::now(),
            frames: 0,
            cpu_time: Duration::ZERO,
            gpu_time: Duration::ZERO,
            gpu_samples: 0,
        }
    }

    fn key(
        &mut self,
        key: KeyCode,
    ) -> Result<()> {
        match key {
            KeyCode::Space => self.paused = !self.paused,
            KeyCode::KeyC => self.culling = !self.culling,
            KeyCode::KeyL => {
                self.forced_lod = match self.forced_lod {
                    None => Some(0),
                    Some(0) => Some(1),
                    Some(1) => Some(2),
                    _ => None,
                }
            },
            KeyCode::KeyV => self.debug = !self.debug,
            KeyCode::KeyM => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.technique.toggle_variant();
                    log::info!("Technique: {}", renderer.technique.name());
                }
                self.stats_since = Instant::now();
                self.frames = 0;
                self.cpu_time = Duration::ZERO;
                self.gpu_time = Duration::ZERO;
                self.gpu_samples = 0;
            },
            _ => (),
        }
        if matches!(key, KeyCode::KeyC | KeyCode::KeyL | KeyCode::KeyV) {
            log::info!(
                "Frustum culling: {}, LOD: {:?} (None auto; 0 near, 1 mid, 2 far), colors: {}",
                self.culling,
                self.forced_lod,
                self.debug
            );
        }
        let edit = match key {
            KeyCode::KeyX => Some(BrushKind::Clear),
            KeyCode::Digit1 => Some(BrushKind::Species(0)),
            KeyCode::Digit2 => Some(BrushKind::Species(1)),
            KeyCode::Digit3 => Some(BrushKind::Species(2)),
            KeyCode::Digit4 => Some(BrushKind::Species(3)),
            KeyCode::BracketLeft => Some(BrushKind::Density(2.0)),
            KeyCode::BracketRight => Some(BrushKind::Density(12.0)),
            KeyCode::Minus => Some(BrushKind::Size(0.6)),
            KeyCode::Equal => Some(BrushKind::Size(1.5)),
            _ => None,
        };
        let mut changed = false;
        if let Some(kind) = edit {
            if let Some(target) = self.camera.ground_target() {
                self.world.brush(target, 3.0, kind);
                changed = true;
                log::info!("Population brush at ({:.2}, {:.2}), radius 3m", target.x, target.y);
            } else {
                log::info!("Aim down at the meadow to edit");
            }
        }
        if key == KeyCode::KeyR {
            self.world.reset();
            changed = true;
        }
        if changed {
            log::info!(
                "Population fields updated: {} leaves, {} layer records; procedural identities unchanged",
                self.world.leaf_count(),
                self.world.layer_count()
            );
        }
        Ok(())
    }

    fn redraw(&mut self) -> Result<()> {
        let start = Instant::now();
        let dt = (start - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = start;
        self.camera.update(&self.keys, dt);
        if !self.paused {
            self.time += dt;
        }
        let renderer = self.renderer.as_mut().expect("redraw after initialization");
        if let Some(sample) = renderer.draw(&Frame {
            world: &self.world,
            camera: &self.camera,
            time: self.time,
            debug: self.debug,
            culling: self.culling,
            forced_lod: self.forced_lod,
        })? {
            self.gpu_time += sample.duration;
            self.gpu_samples += 1;
        }
        self.frames += 1;
        self.cpu_time += start.elapsed();
        if self.stats_since.elapsed().as_secs_f32() >= 1.0 {
            let gpu = if self.gpu_samples == 0 {
                "n/a".to_string()
            } else {
                format!(
                    "{:.2}ms",
                    self.gpu_time.as_secs_f64() * 1000.0 / self.gpu_samples as f64
                )
            };
            let stats = renderer.technique.stats();
            let title = format!(
                "Foliage {} | CPU {:.2}ms | GPU {gpu} | {:.0} FPS | {} {} | {} candidates | {:.0} KiB dynamic",
                renderer.technique.name(),
                self.cpu_time.as_secs_f64() * 1000.0 / self.frames as f64,
                self.frames as f64 / self.stats_since.elapsed().as_secs_f64(),
                stats.records,
                stats.record_label,
                stats.candidates,
                stats.dynamic_bytes as f64 / 1024.0
            );
            renderer.window.set_title(&title);
            log::info!("{title}");
            self.stats_since = Instant::now();
            self.frames = 0;
            self.cpu_time = Duration::ZERO;
            self.gpu_time = Duration::ZERO;
            self.gpu_samples = 0;
        }
        renderer.window.request_redraw();
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) {
        if self.renderer.is_some() {
            return;
        }
        let result = (|| -> Result<Harness> {
            let window = event_loop.create_window(
                Window::default_attributes()
                    .with_title("Foliage | X clear, 1–4 add species, R reset | WASD/arrows move/look")
                    .with_inner_size(winit::dpi::PhysicalSize::new(1280, 720))
                    .with_resizable(false),
            )?;
            Harness::new(window, self.technique)
        })();
        match result {
            Ok(renderer) => {
                renderer.window.request_redraw();
                self.renderer = Some(renderer);
                self.last_frame = Instant::now();
                self.stats_since = Instant::now();
            },
            Err(error) => {
                log::error!("Initialization failed: {error}");
                event_loop.exit();
            },
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _: WindowId,
        event: WindowEvent,
    ) {
        let result = match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                Ok(())
            },
            WindowEvent::Focused(false) => {
                self.keys.clear();
                Ok(())
            },
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        self.keys.insert(key);
                        if key == KeyCode::Escape {
                            event_loop.exit();
                        }
                        if !event.repeat { self.key(key) } else { Ok(()) }
                    } else {
                        self.keys.remove(&key);
                        Ok(())
                    }
                } else {
                    Ok(())
                }
            },
            WindowEvent::RedrawRequested => self.redraw(),
            _ => Ok(()),
        };
        if let Err(error) = result {
            log::error!("Foliage failed: {error}");
            event_loop.exit();
        }
    }
}

pub fn run(technique: TechniqueKind) -> Result<()> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.run_app(&mut App::new(technique))?;
    Ok(())
}
