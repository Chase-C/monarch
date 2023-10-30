//use monarch::vulkan::Monarch;

// use ash::util::*;
// use ash::vk;
// use monarch::*;
// use std::default::Default;
// use std::ffi::CStr;
// use std::io::Cursor;
// use std::mem;
// use std::mem::align_of;

//use std::mem::size_of;

use monarch::{
    device::{DeviceType, BeginFrameDesc},
    monarch::Monarch,
    renderer::{RendererCreateDesc, DeviceCreateDesc},
    swapchain::SwapchainCreateDesc,
    types::{ MonarchBackend, ImageFormat, ImageUsage, PresentMode, Extent2D, ShaderDesc, ShaderEntry, GraphicsStateDesc, BlendState, PrimitiveTopology, FrontFace, PolygonMode, Shader, Handle, CommandPoolType, },
    render_pass::{DrawDesc, DrawArea, PassRendererDesc},
    backend::{MonarchDevice, MonarchSwapchain},
};

use raw_window_handle::HasRawDisplayHandle;
use winit::{
    // event::{ElementState, Event, KeyboardInput, VirtualKeyCode, WindowEvent},
    event_loop::{EventLoop, ControlFlow},
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder, event::{Event, WindowEvent},
};

// use monarch::vulkan::swapchain::MonarchSwapchain;

// #[derive(Clone, Debug, Copy)]
// struct Vertex {
//     pos: [f32; 4],
//     color: [f32; 4],
// }

// Simple offset_of macro akin to C++ offsetof
#[macro_export]
macro_rules! offset_of {
    ($base:path, $field:ident) => {{
        #[allow(unused_unsafe)]
        unsafe {
            let b: $base = mem::zeroed();
            (&b.$field as *const _ as isize) - (&b as *const _ as isize)
        }
    }};
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let title          = "Monarch Triangle Example";
    let mut event_loop = EventLoop::new();
    let window         = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(winit::dpi::LogicalSize::new(1920.0, 1080.0))
        .with_resizable(false)
        .build(&event_loop)?;

    let monarch = Monarch::initialize(
        MonarchBackend::Vulkan,
        RendererCreateDesc {
            application_name:    title,
            application_version: 1,
            raw_display_handle:  Some(window.raw_display_handle()),
            enable_validation:   true,
        },
    )?;

    let surface        = monarch.create_surface(&window)?;
    let device_details = monarch.enumerate_devices(Some(&surface))?;
    let device_id      = device_details.iter()
        .find(|device_details| device_details.device_type == DeviceType::Discrete)
        .map(|device_details| {
            println!("Selected device details: {:?}", device_details);
            device_details.device_id
        });

    let mut device = monarch.create_device(DeviceCreateDesc {
        device_id: device_id.unwrap(),
        graphics_pools: 1,
        compute_pools:  0,
        transfer_pools: 0,
    })?;

    let mut swapchain = monarch.create_swapchain(SwapchainCreateDesc {
        device:        &device,
        surface:       &surface,
        format:        ImageFormat::B8G8R8A8SRGB,
        //format:        ImageFormat::R8G8B8A8SRGB,
        usage:         ImageUsage::Color,
        present_mode:  PresentMode::Fifo,
        image_count:   4,
        extent:        Extent2D { width: 1920, height: 1080 },
        old_swapchain: None,
    })?;

    let shader = device.create_shader(&ShaderDesc {
        debug_name:      Some("triangle".to_string()),
        vertex_shader:   ShaderEntry { byte_code: include_bytes!("assets/shaders/bin/triangle.vert.spv").to_vec(), entry_point: "main".to_string() },
        fragment_shader: ShaderEntry { byte_code: include_bytes!("assets/shaders/bin/triangle.frag.spv").to_vec(), entry_point: "main".to_string() },
        bind_groups:     Vec::new(),
        graphics_state:  GraphicsStateDesc {
            depth_test:         None,
            stencil_test:       None,
            blend_state:        None,
            primitive_topology: PrimitiveTopology::TriangleList,
            enable_cull:        false,
            front_face:         FrontFace::Clockwise,
            line_width:         1.0,
            polygon_mode:       PolygonMode::Fill,
            buffer_bindings:    Vec::new(),
            //buffer_bindings:    vec![
            //    BufferBinding {
            //        stride:     size_of::<Vertex>(),
            //        input_rate: VertexInputRate::Vertex,
            //        attributes: vec![
            //            BufferAttributes { offset: offset_of!(Vertex, pos)   as u32, format: ImageFormat::R32G32B32A32Float },
            //            BufferAttributes { offset: offset_of!(Vertex, color) as u32, format: ImageFormat::R32G32B32A32Float },
            //        ],
            //    },
            //],
            color_formats: vec![ swapchain.image_format() ],
            depth_stencil_format: None,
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
    shader:    Handle<Shader>,
) -> Result<(), Box<dyn std::error::Error>> {
    let frame = device.begin_frame(BeginFrameDesc {
        pool_type: CommandPoolType::Graphics,
        swapchain: Some(&swapchain),
    })?;
    
    let frame_image   = frame.swapchain_image_handle().ok_or("Unable to find swapchain image")?;
    let pass_renderer = frame.begin_rendering(PassRendererDesc {
        draw_area: DrawArea {
            draw_count: 1,                                   
            bounds:     None,
            viewport:   None,
            scissor:    None,
        },
        color_attachments:        vec![ frame_image ],
        depth_stencil_attachment: None,
    })?;
    
    pass_renderer.draw(&DrawDesc {
        shader,
        triangles: 1,
    })?;
    
    frame.end_rendering(pass_renderer)?;
    frame.submit()?;

    Ok(())
}
