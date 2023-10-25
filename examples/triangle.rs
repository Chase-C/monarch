//use monarch::vulkan::Monarch;

// use ash::util::*;
// use ash::vk;
// use monarch::*;
// use std::default::Default;
// use std::ffi::CStr;
// use std::io::Cursor;
// use std::mem;
// use std::mem::align_of;

use std::mem::size_of;

use monarch::{
    device::DeviceType,
    monarch::Monarch,
    renderer::RendererCreateDesc,
    swapchain::SwapchainCreateDesc,
    types::{ MonarchBackend, ImageFormat, ImageUsage, PresentMode, Extent2D, ShaderDesc, ShaderEntry, GraphicsStateDesc, BlendState, PrimitiveTopology, FrontFace, PolygonMode, BufferBinding, VertexInputRate, BufferAttributes }, render_pass::{DrawDesc, DrawArea, RenderPassDesc},
};

use raw_window_handle::HasRawDisplayHandle;
use winit::{
    // event::{ElementState, Event, KeyboardInput, VirtualKeyCode, WindowEvent},
    event_loop::EventLoop,
    // platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
};

// use monarch::vulkan::swapchain::MonarchSwapchain;

#[derive(Clone, Debug, Copy)]
struct Vertex {
    pos: [f32; 4],
    color: [f32; 4],
}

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
    let title      = "Monarch Triangle Example";
    let event_loop = EventLoop::new();
    let window     = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(winit::dpi::LogicalSize::new(1920.0, 1080.0))
        .with_resizable(false)
        .build(&event_loop)
        .unwrap();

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

    let mut device    = monarch.create_device(device_id.unwrap())?;
    let mut swapchain = monarch.create_swapchain(SwapchainCreateDesc {
        device:        &device,
        surface:       &surface,
        format:        ImageFormat::R8G8B8A8Srgb,
        usage:         ImageUsage::Color,
        present_mode:  PresentMode::Immediate,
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
            blend_state:        BlendState::None,
            primitive_topology: PrimitiveTopology::TriangleList,
            enable_cull:        false,
            front_face:         FrontFace::CounterClockwise,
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

    let frame = swapchain.next_frame()?;
    let frame_image = frame.image_handle();
    let render_pass = device.begin_render_pass(RenderPassDesc {
        frame: frame.clone(),
        draw_area: DrawArea {
            draw_count: 1,
            bounds:     None,
            viewport:   None,
            scissor:    None,
        },
        color_attachments:        vec![ frame_image ],
        depth_stencil_attachment: None,
    })?;

    render_pass.draw(&DrawDesc {
        shader,
        triangles: 1,
    })?;

    device.end_render_pass(render_pass)?;
    swapchain.present_frame(frame)?;

    Ok(())
}
