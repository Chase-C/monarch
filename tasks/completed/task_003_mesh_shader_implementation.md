# Task 003: Mesh Shader Implementation and Extension Support

## Objective

Implement complete mesh shader pipeline creation and rendering support in the Vulkan backend, including loading the VK_EXT_mesh_shader extension and replacing the current error stub with functional mesh shader drawing.

## Context

Task 001 established the API structure for mesh shaders with `ShaderDesc::Mesh` and `DrawDesc::Mesh`, but the implementation currently returns an error stating "Mesh shader drawing requires VK_EXT_mesh_shader extension which is not currently loaded". 

Mesh shaders represent a modern replacement for the traditional vertex/geometry shader pipeline, offering:
- More flexible geometry generation and culling
- Better performance for procedural geometry
- Advanced techniques like GPU-driven rendering
- Reduced CPU bottlenecks through GPU-side primitive generation

The architecture should maintain the project's zero-cost abstraction and explicit lifecycle management principles while adding this advanced rendering capability.

## Acceptance Criteria

1. **Extension Loading and Detection**:
   - Load VK_EXT_mesh_shader extension during device creation
   - Detect mesh shader capability in device features
   - Gracefully handle devices that don't support mesh shaders
   - Add capability reporting to device information

2. **Complete Mesh Pipeline Creation**:
   - Implement full mesh pipeline creation in `VulkanResourceManager::create_mesh_pipeline()`
   - Support optional task shader stage (for advanced mesh shading)
   - Handle mesh + fragment shader combinations
   - Properly manage mesh shader modules and pipeline layouts

3. **Functional Mesh Drawing**:
   - Replace the error stub in `VulkanPassRenderer::draw()` for `DrawDesc::Mesh`
   - Implement `vkCmdDrawMeshTasksEXT` command recording
   - Support mesh workgroup specification (x, y, z dimensions)
   - Handle mesh pipeline binding and descriptor sets

4. **Graphics State Integration**:
   - Ensure mesh pipelines respect graphics state (depth test, blending, etc.)
   - Support dynamic viewport and scissor for mesh shaders
   - Handle proper rasterization state for mesh-generated primitives
   - Validate graphics state compatibility with mesh pipeline

5. **Resource Management**:
   - Store mesh pipelines in the existing `VkShader` resource system
   - Support mesh shader resource binding (vertex/index buffers not needed)
   - Handle both task+mesh and mesh-only shader combinations
   - Proper cleanup of mesh shader modules and pipelines

## Implementation Notes

### Key Files to Update

- `crates/gpu/src/vulkan/device.rs` - Add VK_EXT_mesh_shader extension loading
- `crates/gpu/src/vulkan/resource_manager.rs` - Complete `create_mesh_pipeline()` method (currently around line 407)
- `crates/gpu/src/vulkan/pass_renderer.rs` - Replace error stub with `vkCmdDrawMeshTasksEXT` implementation (around line 107)
- `crates/gpu/examples/` - Add mesh shader example demonstrating procedural geometry

### Extension Loading Steps

1. **Device Feature Detection**: Query `VkPhysicalDeviceMeshShaderFeaturesEXT`
2. **Extension Request**: Add `VK_EXT_mesh_shader` to device extensions
3. **Function Loading**: Load `vkCmdDrawMeshTasksEXT` function pointer
4. **Capability Reporting**: Add mesh shader support to device capabilities

### Mesh Pipeline Creation Process

1. **Shader Stages**: Create shader modules for task (optional) and mesh shaders
2. **Pipeline Layout**: Configure descriptor sets and push constants
3. **Graphics Pipeline**: Create graphics pipeline with mesh shader stages
4. **State Configuration**: Set up rasterization, depth, and blend state
5. **Validation**: Ensure mesh shader compatibility with fragment shader

### Mesh Drawing Implementation

```rust
// Replace error stub with actual implementation
DrawDesc::Mesh { shader, workgroups } => {
    let shader_res = resources.shaders.get(shader.key).ok_or("Unable to find shader")?;

    unsafe {
        device.cmd_bind_pipeline(
            self.frame.dispatch_frame.command_buffer,
            vk::PipelineBindPoint::GRAPHICS,
            shader_res.pipeline,
        );

        // Use the loaded mesh shader extension function
        self.frame.dispatcher.device.mesh_shader_ext.cmd_draw_mesh_tasks(
            self.frame.dispatch_frame.command_buffer,
            workgroups[0],
            0,
        );
    }
}
```

### Suggested Mesh Shader Example

```rust
// Procedural triangle mesh example
let mesh_shader = resource_manager.create_shader(&ShaderDesc::Mesh {
    debug_name: Some("procedural_triangles".to_string()),
    task_shader: None, // No task shader for this simple example
    mesh_shader: ShaderEntry {
        byte_code: include_bytes!("shaders/bin/procedural.mesh.spv").to_vec(),
        entry_point: "main".to_string(),
    },
    fragment_shader: ShaderEntry {
        byte_code: include_bytes!("shaders/bin/simple.frag.spv").to_vec(),
        entry_point: "main".to_string(),
    },
    bind_groups: vec![],
    graphics_state: GraphicsStateDesc::default(),
}).expect("Failed to create mesh shader");

// Draw with mesh shader
pass_renderer.draw(&DrawDesc::Mesh {
    shader: mesh_shader,
    workgroups: [triangle_count / 32, 1, 1], // 32 triangles per workgroup
}).expect("Failed to draw with mesh shader");
```

### Testing Requirements

- Unit tests for mesh shader capability detection
- Integration test showing procedural geometry generation
- Compatibility test for devices without mesh shader support
- Performance comparison between mesh and traditional vertex shaders
- Advanced test with task + mesh shader combination

## Performance Considerations

- Mesh shaders should provide performance benefits over traditional geometry pipelines
- Efficient workgroup sizing for optimal GPU utilization
- Minimize descriptor set binding overhead for mesh workloads
- Support for GPU-driven rendering patterns with minimal CPU involvement

## Dependencies

- Requires VK_EXT_mesh_shader extension support (Vulkan 1.3+ or appropriate extensions)
- Understanding of mesh shader programming model and limitations
- Knowledge of modern GPU-driven rendering techniques
- Completed enum-based infrastructure from Task 001

## Documentation Updates

- Document mesh shader capabilities and requirements
- Provide examples of when to use mesh shaders vs traditional vertex shaders
- Add performance guidelines for mesh shader workgroup configuration
- Document device compatibility and fallback strategies

## Fallback Strategy

For devices that don't support mesh shaders:
- Detect capability during device initialization
- Provide clear error messages when attempting to use unsupported features
- Consider automatic fallback to traditional vertex/geometry shaders for simple cases
- Document device requirements and compatibility matrix