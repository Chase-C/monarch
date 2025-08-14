pub mod allocate;
pub mod monarch;
pub mod temp_allocator;
pub mod types;
pub mod vulkan;

#[cfg(test)]
mod compute_test;

pub use monarch::*;
pub use types::*;

pub use vulkan::VulkanApi;
pub use vulkan::renderer::VulkanRenderer;

pub mod traits {
    pub use crate::monarch::{Api, Dispatcher, Frame, PassRenderer, Renderer, ResourceManager, Surface, Swapchain};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mesh_shader_api_structures() {
        // Test that mesh shader API structures can be created
        let _shader_desc = PipelineDesc::default()
            .debug_name("test_mesh".to_string())
            .pipeline_type(PipelineType::Mesh)
            .stages(vec![
                PipelineStageEntry::default()
                    .stage(ShaderStage::Mesh)
                    .byte_code(vec![0x03, 0x02, 0x23, 0x07]) // Mock SPIR-V header
                    .entry_point("main"),
                PipelineStageEntry::default()
                    .stage(ShaderStage::Fragment)
                    .byte_code(vec![0x03, 0x02, 0x23, 0x07]) // Mock SPIR-V header
                    .entry_point("main"),
            ])
            .bind_groups(vec![])
            .graphics_state(Some(GraphicsStateDesc::default()));

        let _draw_desc = DrawDesc::Mesh(MeshDrawDesc {
            shader: Handle::new([0, 0]),
            workgroups: [1, 1, 1],
            bind_groups: Vec::new(),
        });

        // If we reach here, the API structures are properly defined
        assert!(true);
    }

    #[test]
    fn test_default_graphics_state() {
        let state = GraphicsStateDesc::default();

        // Verify default state is sensible
        assert_eq!(state.primitive_topology, PrimitiveTopology::TriangleList);
        assert!(!state.enable_cull);
        assert_eq!(state.line_width, 1.0);
        assert_eq!(state.polygon_mode, PolygonMode::Fill);
        assert_eq!(state.front_face, FrontFace::Clockwise);
        assert!(state.depth_test.is_none());
        assert!(state.stencil_test.is_none());
        assert!(state.blend_state.is_none());
    }
}
