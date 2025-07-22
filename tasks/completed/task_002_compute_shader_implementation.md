# Task 002: Complete Compute Shader Implementation

## Objective

Implement full compute shader pipeline creation and execution in the Vulkan backend, replacing the current "not yet implemented" stub with a working compute pipeline that can dispatch compute workloads.

## Context

Task 001 successfully established the enum-based API structure for compute shaders, but the actual Vulkan compute pipeline creation is currently stubbed out with error returns. The `ShaderDesc::Compute` variant and `ComputeDispatchDesc` are defined, and the `Frame::dispatch_compute()` method exists in the trait, but the Vulkan backend returns placeholder errors.

Modern GPU compute workloads are essential for:
- Physics simulations and particle systems
- Post-processing effects (blur, tone mapping, etc.)
- Data processing and transformations
- Machine learning inference
- General purpose parallel computing (GPGPU)

The existing architecture shows strong patterns around zero-cost abstractions and explicit lifecycle management that should be preserved.

## Acceptance Criteria

1. **Complete Compute Pipeline Creation**: 
   - Implement the full compute pipeline creation logic in `VulkanResourceManager::create_compute_pipeline()`
   - Handle descriptor set layouts, push constants, and specialization constants
   - Properly manage compute shader modules and pipeline layout

2. **Functional Compute Dispatch**:
   - Complete the `Frame::dispatch_compute()` implementation in `VulkanFrame`
   - Support workgroup dimension specification (x, y, z)
   - Handle compute pipeline binding and descriptor set binding

3. **Resource Binding Support**:
   - Ensure compute shaders can bind to storage buffers, uniform buffers, and storage images
   - Support dynamic descriptor set updates for compute workloads
   - Validate descriptor set compatibility with compute pipeline layouts

4. **Memory Barriers and Synchronization**:
   - Add compute-appropriate memory barriers after dispatch
   - Support buffer and image memory barriers for compute-graphics transitions
   - Handle proper pipeline stage synchronization

5. **Example Implementation**:
   - Create a simple compute shader example (e.g., parallel array processing)
   - Demonstrate buffer-to-buffer compute operations
   - Show integration with existing graphics pipeline

## Implementation Notes

### Key Files to Update

- `crates/gpu/src/vulkan/resource_manager.rs` - Complete `create_compute_pipeline()` method (currently around line 394)
- `crates/gpu/src/vulkan/frame.rs` - Complete `dispatch_compute()` method (currently around line 459)
- `crates/gpu/examples/` - Add new compute shader example

### Compute Pipeline Creation Steps

1. **Shader Module Creation**: Load and create compute shader modules from SPIR-V bytecode
2. **Pipeline Layout**: Create pipeline layout with descriptor set layouts and push constant ranges
3. **Compute Pipeline**: Create `VkComputePipeline` with shader stage and layout
4. **Resource Management**: Store pipeline and layout in `VkShader` resource handle

### Compute Dispatch Implementation

1. **Pipeline Binding**: Bind compute pipeline to command buffer
2. **Descriptor Binding**: Bind descriptor sets for buffer/image access
3. **Dispatch**: Execute `vkCmdDispatch` with workgroup dimensions
4. **Barriers**: Insert appropriate memory barriers for subsequent operations

### Suggested Compute Example

```rust
// Simple parallel array addition example
let compute_shader = resource_manager.create_shader(&ShaderDesc::Compute {
    debug_name: Some("array_add".to_string()),
    compute_shader: ShaderEntry {
        byte_code: include_bytes!("shaders/bin/array_add.comp.spv").to_vec(),
        entry_point: "main".to_string(),
    },
    bind_groups: vec![storage_bind_group_layout],
}).expect("Failed to create compute shader");

// Dispatch compute work
frame.dispatch_compute(ComputeDispatchDesc {
    shader: compute_shader,
    workgroups: [array_size / 64, 1, 1], // 64 threads per workgroup
}).expect("Failed to dispatch compute");
```

### Testing Requirements

- Unit tests for compute pipeline creation and validation
- Integration test showing buffer modification by compute shader
- Performance test comparing compute vs CPU for simple operations
- Verify compute-graphics interoperability (compute writes, graphics reads)

## Performance Considerations

- Compute pipelines should maintain zero-cost abstraction properties
- No additional overhead compared to direct Vulkan compute pipeline usage
- Efficient workgroup size calculations and dispatch optimization hints
- Minimal descriptor set binding overhead

## Dependencies

- Requires completed enum-based shader infrastructure from Task 001
- Understanding of Vulkan compute pipeline creation and dispatch semantics
- Knowledge of SPIR-V compute shader structure and resource binding

## Documentation Updates

- Add compute shader usage examples to API documentation
- Document compute-graphics synchronization patterns
- Provide performance guidelines for compute workgroup sizing