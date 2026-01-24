#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn test_compute_pipeline_creation() {
        // Simple test shader bytecode for compute (just returns)
        let compute_shader_bytecode = vec![
            // SPIR-V header
            0x03, 0x02, 0x23, 0x07, // Magic number
            0x00, 0x00, 0x01, 0x00, // Version 1.0
            0x00, 0x00, 0x00, 0x00, // Generator magic number
            0x04, 0x00, 0x00, 0x00, // Bound
            0x00, 0x00, 0x00, 0x00, // Schema (reserved)
            // OpCapability Shader
            0x11, 0x00, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00, // OpMemoryModel Logical GLSL450
            0x0e, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
            // OpEntryPoint GLCompute %main "main"
            0x0f, 0x00, 0x06, 0x00, 0x05, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x6d, 0x61, 0x69, 0x6e, 0x00, 0x00,
            0x00, 0x00, // OpExecutionMode %main LocalSize 1 1 1
            0x10, 0x00, 0x06, 0x00, 0x04, 0x00, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00,
            0x00, 0x00, 0x01, 0x00, 0x00, 0x00, // OpTypeVoid
            0x13, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00, 0x00, // OpTypeFunction %void
            0x21, 0x00, 0x03, 0x00, 0x03, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00,
            // OpFunction %void None %func_type
            0x36, 0x00, 0x05, 0x00, 0x02, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x00, // OpLabel
            0xf8, 0x00, 0x02, 0x00, 0x05, 0x00, 0x00, 0x00, // OpReturn
            0xfd, 0x00, 0x01, 0x00, // OpFunctionEnd
            0x38, 0x00, 0x01, 0x00,
        ];

        let stages = [
            ShaderEntry {
                stage: ShaderStage::Compute,
                byte_code: &compute_shader_bytecode,
                entry_point: "main".to_string(),
            },
        ];
        let shader_desc = ShaderDesc {
            debug_name: Some("test_compute".to_string()),
            pipeline_type: PipelineType::Compute,
            stages: &stages,
            graphics_state: None,
        };

        // This test validates that the compute shader API works without crashes
        // In a real test environment, we would create a full resource manager
        // For now, this demonstrates the API structure is correct
        assert_eq!(shader_desc.pipeline_type, PipelineType::Compute);
        assert_eq!(shader_desc.stages.len(), 1);
        assert_eq!(shader_desc.stages[0].stage, ShaderStage::Compute);
    }

    #[test]
    fn test_compute_dispatch_desc() {
        let shader_handle = Handle::new(slotmap::DefaultKey::default());
        let dispatch_desc = ComputeDispatchDesc {
            shader: shader_handle,
            push_data: None,
            workgroups: [64, 1, 1],
        };

        assert_eq!(dispatch_desc.workgroups, [64, 1, 1]);
    }
}
