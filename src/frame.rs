use std::error::Error;

use crate::{
    MonarchPassRenderer,
    PassRendererVariant,
    types,
    vulkan::{ frame::VulkanFrame, pass_renderer::VulkanPassRenderer },
};

pub struct MonarchFrame<'a>(pub(crate) FrameVariant<'a>);

pub(crate) enum FrameVariant<'a> {
    Vulkan(VulkanFrame<'a>),
}
