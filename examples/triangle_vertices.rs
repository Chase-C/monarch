use log::{ debug, info, LevelFilter };

use monarch::{
    types,
    vulkan::{renderer::VulkanRenderer, VulkanApi},
    Api,
    Device,
    Dispatcher,
    PassRenderer,
    Renderer,
    ResourceManager,
    Swapchain,
};

use raw_window_handle::HasDisplayHandle;
use winit::{
    event::WindowEvent,
    event_loop::{ EventLoop, ControlFlow },
    window::Window,
};

#[derive(Clone, Debug, Copy)]
struct Vertex {
    pos:   [ f32; 4 ],
    color: [ f32; 4 ],
}

const VERTICES: [ Vertex; 3 ] = [
    Vertex {
        pos:   [ -1.0, 1.0, 0.0, 1.0 ],
        color: [  0.0, 1.0, 0.0, 1.0 ],
    },
    Vertex {
        pos:   [ 1.0, 1.0, 0.0, 1.0 ],
        color: [ 0.0, 0.0, 1.0, 1.0 ],
    },
    Vertex {
        pos:   [ 0.0, -1.0, 0.0, 1.0 ],
        color: [ 1.0,  0.0, 0.0, 1.0 ],
    },
];

struct AppState<A: monarch::Api> {
    pub window:        winit::window::Window,
    pub swapchain:     A::Swapchain,
    pub dispatcher:    Dispatcher<A::Dispatcher, (types::Graphics, (), (), types::Present)>,
    pub shader:        types::Handle<types::Shader>,
    pub vertex_buffer: types::Handle<types::Buffer>,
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
        window_id: winit::window::WindowId,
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
                    state.vertex_buffer,
                ).expect("Rendering failed");
            }
            _ => (),
        }
    }
}

// Simple offset_of macro akin to C++ offsetof
#[macro_export]
macro_rules! offset_of {
    ($base:path, $field:ident) => {{
        #[allow(unused_unsafe)]
        unsafe {
            let b: $base = std::mem::zeroed();
            (&b.$field as *const _ as isize) - (&b as *const _ as isize)
        }
    }};
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::builder().filter_level(LevelFilter::Debug).try_init()?;

    let event_loop = EventLoop::new()?;
    let mut app = App::new(|event_loop| {
        let title        = "Monarch Triangle Vertices Example";
        let window_attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(1920.0, 1080.0))
            .with_resizable(false);

        let window = event_loop.create_window(window_attrs).unwrap();

        let renderer = VulkanRenderer::initialize(
            types::RendererCreateDesc {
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
            types::DispatcherDesc::<(types::Graphics, types::Present)>::new(),
        ))?;

        let (mut resource_manager, dispatchers) = device.device_resources()?;

        let swapchain = renderer.create_swapchain(types::SwapchainCreateDesc {
            resource_manager: resource_manager.clone(),
            surface:          surface.clone(),
            format:           types::ImageFormat::B8G8R8A8SRGB,
            usage:            types::ImageUsage::Color,
            present_mode:     types::PresentMode::Fifo,
            image_count:      4,
            extent:           types::Extent2D { width: 1920, height: 1080 },
            old_swapchain:    None,
        })?;

        let shader = resource_manager.create_shader(&types::ShaderDesc {
            debug_name:    Some("triangle".to_string()),
            vertex_shader: types::ShaderEntry {
                byte_code:   include_bytes!("shaders/bin/triangle_vertices.vert.spv").to_vec(),
                entry_point: "main".to_string(),
            },
            fragment_shader: types::ShaderEntry {
                byte_code:   include_bytes!("shaders/bin/triangle.frag.spv").to_vec(),
                entry_point: "main".to_string(),
            },
            bind_groups:    Vec::new(),
            graphics_state: types::GraphicsStateDesc {
                color_formats: vec![ swapchain.image_format() ],
                buffer_bindings: vec![
                   types::BufferBinding {
                       stride:     std::mem::size_of::<Vertex>() as _,
                       input_rate: types::InputRate::Vertex,
                       attributes: vec![
                           types::BufferAttributes { offset: offset_of!(Vertex, pos)   as u32, format: types::ImageFormat::R32G32B32A32Float },
                           types::BufferAttributes { offset: offset_of!(Vertex, color) as u32, format: types::ImageFormat::R32G32B32A32Float },
                       ],
                   },
                ],
                ..Default::default()
            },
        })?;

        let vertex_buffer = resource_manager.create_buffer(&types::BufferDesc {
            debug_name: Some("triangle vertex buffer".to_string()),
            size:       3 * std::mem::size_of::<Vertex>(),
            usage:      types::BufferUsage::Vertex,
            location:   types::MemoryLocation::CpuToGpu,
        })?;

        resource_manager.copy_slice_to_buffer(vertex_buffer, &VERTICES)?;

        Ok(AppState::<VulkanApi> {
            window,
            swapchain,
            shader,
            vertex_buffer,
            dispatcher: dispatchers.0,
        })
    });

    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut app)?;

    Ok(())
}

fn render<A: Api>(
    dispatcher:    &mut Dispatcher<A::Dispatcher, (types::Graphics, (), (), types::Present)>,
    swapchain:     <A as Api>::Swapchain,
    //dispatcher:    &mut MonarchGraphicsDispatcher + MonarchPresentDispatcher,
    shader:        types::Handle<types::Shader>,
    vertex_buffer: types::Handle<types::Buffer>,
) -> Result<(), Box<dyn std::error::Error>> {
    let frame         = dispatcher.begin_frame(types::BeginFrameDesc { swapchain: Some(swapchain) })?;
    let frame_image   = frame.swapchain_image();
    let pass_renderer = frame.begin_rendering(types::PassRendererDesc {
        color_attachments: vec![ frame_image ],
        ..Default::default()
    })?;
    
    pass_renderer.draw(&types::DrawDesc {
        shader,
        triangles: 1,
        vertex_buffer: Some(vertex_buffer),
        ..Default::default()
    })?;
    
    frame.end_rendering(pass_renderer)?;
    frame.submit()?;

    Ok(())
}
