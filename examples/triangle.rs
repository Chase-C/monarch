use log::LevelFilter;
use monarch::{
    monarch::{ Monarch, MonarchBackend, MonarchDevice, MonarchSwapchain },
    types,
};

use raw_window_handle::HasRawDisplayHandle;
use winit::{
    event::{ Event, WindowEvent },
    event_loop::{ EventLoop, ControlFlow },
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = env_logger::builder()
        .filter_level(LevelFilter::Debug)
        .try_init();

    let title          = "Monarch Triangle Example";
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
        .find(|device_details| device_details.device_type == types::DeviceType::Discrete)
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
        vertex_shader:   types::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.vert.spv").to_vec(), entry_point: "main".to_string() },
        fragment_shader: types::ShaderEntry { byte_code: include_bytes!("shaders/bin/triangle.frag.spv").to_vec(), entry_point: "main".to_string() },
        bind_groups:     Vec::new(),
        graphics_state:  types::GraphicsStateDesc {
            color_formats: vec![ swapchain.image_format() ],
            ..Default::default()
        },
    })?;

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

                render(&mut device, &mut swapchain, shader).unwrap();
            }
            _ => (),
        }
    });

    Ok(())
}

fn render(
    device:    &mut MonarchDevice,
    swapchain: &mut MonarchSwapchain,
    shader:    types::Handle<types::Shader>,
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
    })?;
    
    frame.end_rendering(pass_renderer)?;
    frame.submit()?;

    Ok(())
}
