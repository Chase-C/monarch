//! Basic triangle example using monarch-renderer.
//!
//! This example mirrors `monarch-gpu/examples/triangle.rs` but demonstrates
//! the simplified API provided by monarch-renderer. The triangle vertices are
//! hardcoded in the vertex shader.
//!
//! Compare the initialization code here (~10 lines) vs monarch-gpu (~40 lines).

use log::{debug, info, LevelFilter};
use winit::{
    event::WindowEvent,
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

use monarch_gpu::{
    traits::ResourceManager,
    types::commands::GraphicsDrawDesc,
    VulkanApi,
};
use monarch_renderer::{DefaultRenderer, Extent2D, Material, Renderer, RendererDesc, SwapchainPassDesc};

struct AppState {
    renderer: DefaultRenderer<VulkanApi>,
    material: Material,
    _window: Window,
}

struct App {
    state: Option<AppState>,
    frame: u32,
}

impl winit::application::ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let title = "Monarch Render Triangle Example";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
            .with_resizable(false);

        let window = event_loop.create_window(window_attrs).unwrap();

        // Initialize renderer - handles device, surface, swapchain automatically
        let mut renderer = DefaultRenderer::<VulkanApi>::new(
            RendererDesc::new(&window, Extent2D { width: 720, height: 480 })
                .application_name(title),
        )
        .expect("Failed to create renderer");

        // Get swapchain format before borrowing resource manager
        let swapchain_format = renderer.swapchain_format();

        // Create shader pipeline
        let shader = renderer
            .resource_manager_mut()
            .create_pipeline(
                &monarch_gpu::PipelineDesc::default()
                    .debug_name("triangle")
                    .pipeline_type(monarch_gpu::PipelineType::Graphics)
                    .stages(&[
                        monarch_gpu::ShaderEntry::default()
                            .stage(monarch_gpu::ShaderStage::Vertex)
                            .byte_code(include_bytes!(
                                "../../gpu/examples/shaders/bin/triangle.vert.spv"
                            )),
                        monarch_gpu::ShaderEntry::default()
                            .stage(monarch_gpu::ShaderStage::Fragment)
                            .byte_code(include_bytes!(
                                "../../gpu/examples/shaders/bin/triangle.frag.spv"
                            )),
                    ])
                    .graphics_state(
                        monarch_gpu::GraphicsStateDesc::default()
                            .color_formats(&[swapchain_format]),
                    ),
            )
            .expect("Failed to create shader");

        let material = Material::from_pipeline(shader);

        self.state = Some(AppState {
            renderer,
            material,
            _window: window,
        });
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                debug!("Closing window");
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if self.frame % 60 == 0 {
                    info!("Frame: {}", self.frame);
                }
                self.frame += 1;

                let state = self.state.as_ref().unwrap();

                // Begin frame
                let frame = state
                    .renderer
                    .begin_frame()
                    .expect("Failed to begin frame");

                // Begin render pass and draw
                {
                    let pass = frame
                        .begin_swapchain_pass(SwapchainPassDesc::default())
                        .expect("Failed to begin render pass");

                    pass.draw_raw(
                        &GraphicsDrawDesc::new(state.material.pipeline()).triangles(1),
                    )
                    .expect("Failed to draw");
                }

                // Submit frame
                frame.submit().expect("Failed to submit frame");
            }
            _ => (),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder()
        .filter_level(LevelFilter::Debug)
        .try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App {
        state: None,
        frame: 0,
    };

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}
