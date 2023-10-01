//use monarch::vulkan::Monarch;

// use ash::util::*;
// use ash::vk;
// use monarch::*;
// use std::default::Default;
// use std::ffi::CStr;
// use std::io::Cursor;
// use std::mem;
// use std::mem::align_of;

use monarch::vulkan::backend::VulkanBackend;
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
    let event_loop = EventLoop::new();
    let _window = WindowBuilder::new()
        .with_title("Monarch Test")
        .with_inner_size(winit::dpi::LogicalSize::new(1920.0, 1080.0))
        .with_resizable(false)
        .build(&event_loop)
        .unwrap();

    let monarch = monarch::monarch::Monarch::new(VulkanBackend);
    let renderer = monarch.backend::

    Ok(())
}
