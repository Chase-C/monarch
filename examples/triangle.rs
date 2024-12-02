use log::{ debug, info, LevelFilter };

use monarch::traits::*;

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ EventLoop, ControlFlow },
    window::Window,
};

struct AppState<A: monarch::Api> {
    pub _window:    winit::window::Window,
    pub swapchain:  A::Swapchain,
    pub dispatcher: monarch::Dispatcher<A::Dispatcher, (monarch::Graphics, (), (), monarch::Present)>,
    pub shader:     monarch::Handle<monarch::Shader>,
}

struct App<A, F>
where A: monarch::Api,
      F: FnMut(&winit::event_loop::ActiveEventLoop) -> Result<AppState<A>, Box<dyn std::error::Error>>,
{
    pub builder: F,
    pub state:   Option<AppState<A>>,
    pub frame:   u32,
}

impl<A, F> App<A, F>
    where A: monarch::Api,
          F: FnMut(&winit::event_loop::ActiveEventLoop) -> Result<AppState<A>, Box<dyn std::error::Error>>,
{
    pub fn new(
        builder: F,
    ) -> Self {
        Self { builder, state: None, frame: 0 }
    }
}

impl<A, F> winit::application::ApplicationHandler for App<A, F>
    where A: monarch::Api,
          F: FnMut(&winit::event_loop::ActiveEventLoop) -> Result<AppState<A>, Box<dyn std::error::Error>>,
{
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.state.is_none() {
            self.state = Some((self.builder)(event_loop).unwrap());
        }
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
            },
            WindowEvent::RedrawRequested => {
                if self.frame % 60 == 0 {
                    info!("Frame: {}", self.frame);
                }

                self.frame += 1;
                let state = self.state.as_mut().unwrap();

                render::<A>(
                    &mut state.dispatcher,
                    state.swapchain.clone(),
                    state.shader,
                ).expect("Rendering failed");
            }
            _ => (),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder().filter_level(LevelFilter::Debug).try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App::new(|event_loop| {
        let title        = "Monarch Triangle Example";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(720.0, 480.0))
            .with_resizable(false);

        let window = event_loop.create_window(window_attrs).unwrap();

        let renderer = monarch::VulkanRenderer::initialize(
            monarch::RendererCreateDesc {
                application_name:    title,
                application_version: 1,
                raw_display_handle:  Some(window.display_handle()?.as_raw()),
                enable_validation:   true,
            },
        )?;

        let surface        = renderer.create_surface(&window)?;
        let device_details = renderer.enumerate_devices(Some(&surface))?;
        let device_id      = device_details.iter().next().map(|details| { details.device_id });

        let mut device = renderer.create_device(device_id.unwrap(), (
            monarch::DispatcherDesc::<(monarch::Graphics, monarch::Present)>::new(),
        ))?;

        let (mut resource_manager, dispatchers) = device.device_resources()?;

        let swapchain = renderer.create_swapchain(monarch::SwapchainCreateDesc {
            resource_manager: resource_manager.clone(),
            surface:          surface.clone(),
            format:           monarch::ImageFormat::B8G8R8A8SRGB,
            usage:            monarch::ImageUsage::Color,
            present_mode:     monarch::PresentMode::Fifo,
            image_count:      4,
            extent:           monarch::Extent2D { width: 720, height: 480 },
            old_swapchain:    None,
        })?;

        let shader = resource_manager.create_shader(&monarch::ShaderDesc {
            debug_name:      Some("triangle".to_string()),
            vertex_shader:   monarch::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.vert.spv").to_vec(), entry_point: "main".to_string() },
            fragment_shader: monarch::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.frag.spv").to_vec(), entry_point: "main".to_string() },
            bind_groups:     Vec::new(),
            graphics_state:  monarch::GraphicsStateDesc {
                color_formats: vec![ swapchain.image_format() ],
                ..Default::default()
            },
        })?;

        Ok(AppState::<monarch::VulkanApi> {
            _window: window,
            swapchain,
            shader,
            dispatcher: dispatchers.0,
        })
    });

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}

fn render<A: monarch::Api>(
    dispatcher:    &mut monarch::Dispatcher<A::Dispatcher, (monarch::Graphics, (), (), monarch::Present)>,
    swapchain:     <A as monarch::Api>::Swapchain,
    shader:        monarch::Handle<monarch::Shader>,
) -> Result<(), Box<dyn std::error::Error>> {
    let frame         = dispatcher.begin_frame(monarch::BeginFrameDesc { swapchain: Some(swapchain) })?;
    let frame_image   = frame.swapchain_image();
    let pass_renderer = frame.begin_rendering(monarch::PassRendererDesc {
        color_attachments: vec![ frame_image ],
        ..Default::default()
    })?;
    
    pass_renderer.draw(&monarch::DrawDesc { shader, triangles: 1, ..Default::default() })?;
    
    frame.end_rendering(pass_renderer)?;
    frame.submit()?;

    Ok(())
}
