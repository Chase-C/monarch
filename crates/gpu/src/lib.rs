pub mod allocate;
pub mod gpu;
pub mod init;
pub mod temp_allocator;
pub mod types;
pub mod vulkan;

#[cfg(test)]
mod compute_test;

pub use gpu::*;
pub use types::*;

pub use init::{
    GpuState, GpuContext, initialize,
    resolve_swapchain_config, can_satisfy_dispatchers,
    predict_capabilities, select_device,
};

/// Re-export the `GpuState` derive macro.
/// Both the trait and derive macro share the name `GpuState`:
/// `#[derive(GpuState)]` invokes the macro, `impl GpuState<A>` refers to the trait.
pub use monarch_gpu_macros::GpuState;

pub use vulkan::VulkanApi;
pub use vulkan::instance::VulkanInstance;

pub mod traits {
    pub use crate::gpu::{Api, Dispatcher, CommandBuffer, PassRenderer, Instance, ResourceManager, Surface, Swapchain};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mesh_shader_api_structures() {
        // Test that mesh shader API structures can be created
        let stages = [
            ShaderEntry {
                stage: ShaderStage::Mesh,
                byte_code: &[0x03, 0x02, 0x23, 0x07], // Mock SPIR-V header
                entry_point: "main".to_string(),
            },
            ShaderEntry {
                stage: ShaderStage::Fragment,
                byte_code: &[0x03, 0x02, 0x23, 0x07], // Mock SPIR-V header
                entry_point: "main".to_string(),
            },
        ];
        let _shader_desc = ShaderDesc {
            debug_name: Some("test_mesh".to_string()),
            pipeline_type: PipelineType::Mesh,
            stages: &stages,
            graphics_state: Some(GraphicsStateDesc::default()),
        };

        let _draw_desc = MeshDrawDesc {
            shader: Handle::new(slotmap::DefaultKey::default()),
            push_data: None,
            workgroups: [1, 1, 1],
        };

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
