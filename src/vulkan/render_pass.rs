use std::error::Error;

use crate::render_pass::{ DrawDesc, BackendPassRenderer };

use super::frame::VulkanFrame;

pub(crate) struct VulkanPassRenderer<'a, 'b, 'c> {
    pub(crate) frame: &'a VulkanFrame<'b, 'c>,
}

impl<'a, 'b, 'c> VulkanPassRenderer<'a, 'b, 'c> {
    pub(crate) fn draw(
        &self,
        draw_desc: &DrawDesc,
    ) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
}

impl<'a, 'b, 'c> BackendPassRenderer for VulkanPassRenderer<'a, 'b, 'c> { }
