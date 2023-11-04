use log::LevelFilter;
use monarch::{ Monarch, MonarchBackend, MonarchDevice, MonarchSwapchain, types };
use raw_window_handle::HasRawDisplayHandle;
use winit::{
    event::{ Event, WindowEvent },
    event_loop::{ EventLoop, ControlFlow },
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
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

    let title          = "Monarch Triangle Vertices Example";
    let mut event_loop = EventLoop::new();
    let window         = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(winit::dpi::LogicalSize::new(1920.0, 1080.0))
        .with_resizable(false)
        .build(&event_loop)?;

    let monarch = Monarch::initialize(
        MonarchBackend::Vulkan,
        types::RendererCreateDesc {
            application_name:    title,
            application_version: 1,
            raw_display_handle:  Some(window.raw_display_handle()),
            enable_validation:   true,
        },
    )?;

    let surface        = monarch.create_surface(&window)?;
    let device_details = monarch.enumerate_devices(Some(&surface))?;
    let device_id      = device_details.iter()
        .find(|device_details| device_details.device_type != types::DeviceType::Discrete)
        .map(|device_details| {
            println!("Selected device details: {:?}", device_details);
            device_details.device_id
        });

    let mut device = monarch.create_device(types::DeviceCreateDesc {
        device_id: device_id.unwrap(),
        graphics_pools: 1,
        compute_pools:  0,
        transfer_pools: 0,
    })?;

    let mut swapchain = monarch.create_swapchain(types::SwapchainCreateDesc {
        device:        &mut device,
        surface:       &surface,
        format:        types::ImageFormat::B8G8R8A8SRGB,
        usage:         types::ImageUsage::Color,
        present_mode:  types::PresentMode::Fifo,
        image_count:   4,
        extent:        types::Extent2D { width: 1920, height: 1080 },
        old_swapchain: None,
    })?;

    let shader = device.create_shader(&types::ShaderDesc {
        debug_name:      Some("triangle".to_string()),
        vertex_shader:   types::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle_vertices.vert.spv").to_vec(), entry_point: "main".to_string() },
        fragment_shader: types::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.frag.spv").to_vec(),          entry_point: "main".to_string() },
        bind_groups:     Vec::new(),
        graphics_state:  types::GraphicsStateDesc {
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

    let vertex_buffer = device.create_buffer(&types::BufferDesc {
        debug_name: Some("triangle vertex buffer".to_string()),
        size:       3 * std::mem::size_of::<Vertex>(),
        usage:      types::BufferUsage::Vertex,
        location:   types::MemoryLocation::CpuToGpu,
    })?;

    device.copy_slice_to_buffer(vertex_buffer, &VERTICES)?;

    let mut frame = 0;
    event_loop.run_return(move |event, _, control_flow| {
        *control_flow = ControlFlow::Poll;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
            } if window_id == window.id() => control_flow.set_exit(),
            Event::MainEventsCleared => {
                println!("Frame: {}", frame);
                frame += 1;

                render(
                    &mut device,
                    &mut swapchain,
                    shader,
                    vertex_buffer,
                ).unwrap();
            }
            _ => (),
        }
    });

    Ok(())
}

fn render(
    device:        &mut MonarchDevice,
    swapchain:     &mut MonarchSwapchain,
    shader:        types::Handle<types::Shader>,
    vertex_buffer: types::Handle<types::Buffer>,
) -> Result<(), Box<dyn std::error::Error>> {
    let frame = device.begin_frame(types::BeginFrameDesc {
        pool_type: types::FrameType::Graphics,
        swapchain: Some(&swapchain),
    })?;
    
    let frame_image   = frame.swapchain_image_handle().ok_or("Unable to find swapchain image")?;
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
