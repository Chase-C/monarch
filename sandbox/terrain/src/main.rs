mod lod;
mod renderer;
mod streaming;
mod terrain;

use std::{collections::HashSet, time::Instant};

use glam::{DVec3, Mat4, Vec3};
use renderer::Renderer;
use terrain::World;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window},
};

type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

struct Camera {
    eye: DVec3,
    yaw: f32,
    pitch: f32,
}

impl Camera {
    fn forward(&self) -> Vec3 {
        Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }

    fn matrix(
        &self,
        aspect: f32,
    ) -> Mat4 {
        let mut projection = Mat4::perspective_rh(65.0_f32.to_radians(), aspect, 0.1, streaming::DRAW_DISTANCE + 32.0);
        projection.y_axis.y *= -1.0;
        projection * Mat4::look_to_rh(Vec3::ZERO, self.forward(), Vec3::Y)
    }
}

struct State {
    renderer: Renderer,
    world: World,
    camera: Camera,
    keys: HashSet<KeyCode>,
    captured: bool,
    carve: bool,
    add: bool,
    radius: f64,
    last_frame: Instant,
    last_title: Instant,
    paused: bool,
}

impl State {
    fn release(&mut self) {
        self.captured = false;
        self.carve = false;
        self.add = false;
        self.keys.clear();
        let _ = self.renderer.window.set_cursor_grab(CursorGrabMode::None);
        self.renderer.window.set_cursor_visible(true);
    }

    fn frame(&mut self) -> Result<()> {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        if self.paused {
            return Ok(());
        }
        let down = |key| if self.keys.contains(&key) { 1.0 } else { 0.0 };
        let forward = self.camera.forward();
        let right = forward.cross(Vec3::Y).normalize();
        let movement = forward * (down(KeyCode::KeyW) - down(KeyCode::KeyS))
            + right * (down(KeyCode::KeyD) - down(KeyCode::KeyA))
            + Vec3::Y * (down(KeyCode::Space) - down(KeyCode::ControlLeft));
        let speed = if self.keys.contains(&KeyCode::ShiftLeft) {
            30.0
        } else {
            10.0
        };
        self.camera.eye += movement.normalize_or_zero().as_dvec3() * (speed * dt) as f64;
        self.renderer.collect_meshes()?;
        let hit = self.world.raycast(self.camera.eye, forward.as_dvec3(), 32.0);
        if let Some(center) = hit.filter(|_| self.captured && self.carve != self.add) {
            let strength = if self.add { 18.0 } else { -18.0 } * dt;
            let dirty = self.world.brush(center, self.radius, strength);
            self.renderer.invalidate(dirty);
        }
        self.renderer.stream(&self.world, self.camera.eye)?;
        match self.renderer.draw(&self.camera, hit.map(|p| (p, self.radius))) {
            Ok(()) => {},
            Err(err)
                if matches!(
                    err.downcast_ref::<monarch_gpu::SwapchainError>(),
                    Some(monarch_gpu::SwapchainError::OutOfDate | monarch_gpu::SwapchainError::Suboptimal)
                ) =>
            {
                let size = self.renderer.window.inner_size();
                self.paused = !self.renderer.resize(size.width, size.height)?;
            },
            Err(err) => return Err(err),
        }
        if now.duration_since(self.last_title).as_secs_f32() > 0.25 {
            self.renderer.window.set_title(&format!(
                "Terrain | WASD fly · Space/Ctrl up/down · Shift fast | LMB carve / RMB add · Wheel radius {:.1} | Esc release | {} chunks · {} pending · {}k triangles",
                self.radius, self.renderer.chunk_count(), self.renderer.pending_count(), self.renderer.triangle_count() / 1000
            ));
            self.last_title = now;
        }
        if !self.paused {
            self.renderer.window.request_redraw();
        }
        Ok(())
    }
}

#[derive(Default)]
struct App {
    state: Option<State>,
    error: Option<Box<dyn std::error::Error>>,
}

impl App {
    fn fail(
        &mut self,
        event_loop: &ActiveEventLoop,
        error: Box<dyn std::error::Error>,
    ) {
        log::error!("{error}");
        self.error = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) {
        if self.state.is_some() {
            return;
        }
        let initialize = || -> Result<State> {
            let window = event_loop.create_window(
                Window::default_attributes()
                    .with_title("Terrain — click to capture mouse")
                    .with_inner_size(winit::dpi::LogicalSize::new(1280, 720)),
            )?;
            let renderer = Renderer::new(window)?;
            renderer.window.request_redraw();
            let world = World::default();
            let eye = DVec3::new(10.0, world.sample([10, 0, 22]) as f64 + 6.0, 22.0);
            Ok(State {
                renderer,
                world,
                camera: Camera {
                    eye,
                    yaw: 2.8,
                    pitch: -0.15,
                },
                keys: HashSet::new(),
                captured: false,
                carve: false,
                add: false,
                radius: 3.0,
                last_frame: Instant::now(),
                last_title: Instant::now(),
                paused: false,
            })
        };
        match initialize() {
            Ok(state) => self.state = Some(state),
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        _: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if let Some(state) = self.state.as_mut()
            && let DeviceEvent::MouseMotion { delta } = event
            && state.captured
        {
            state.camera.yaw += delta.0 as f32 * 0.002;
            state.camera.pitch = (state.camera.pitch - delta.1 as f32 * 0.002).clamp(-1.54, 1.54);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => state.release(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if key == KeyCode::Escape && event.state.is_pressed() {
                        state.release();
                    } else if event.state.is_pressed() && state.captured {
                        state.keys.insert(key);
                    } else {
                        state.keys.remove(&key);
                    }
                }
            },
            WindowEvent::MouseInput {
                state: button_state,
                button,
                ..
            } => {
                let pressed = button_state == ElementState::Pressed;
                if !state.captured && pressed && button == MouseButton::Left {
                    let window = &state.renderer.window;
                    if window
                        .set_cursor_grab(CursorGrabMode::Locked)
                        .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
                        .is_ok()
                    {
                        state.captured = true;
                        window.set_cursor_visible(false);
                    }
                } else if state.captured {
                    match button {
                        MouseButton::Left => state.carve = pressed,
                        MouseButton::Right => state.add = pressed,
                        _ => {},
                    }
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
                };
                state.radius = (state.radius + amount * 0.5).clamp(1.0, 8.0);
            },
            WindowEvent::Resized(size) => match state.renderer.resize(size.width, size.height) {
                Ok(active) => {
                    state.paused = !active;
                    state.last_frame = Instant::now();
                    if active {
                        state.renderer.window.request_redraw();
                    }
                },
                Err(error) => self.fail(event_loop, error),
            },
            WindowEvent::RedrawRequested => {
                if let Err(error) = state.frame() {
                    self.fail(event_loop, error);
                }
            },
            _ => {},
        }
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::default();
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.error {
        return Err(error);
    }
    Ok(())
}
