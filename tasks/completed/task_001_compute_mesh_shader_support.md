# Task 001: Compute and Mesh Shader Support

## Objective

Extend the current `ShaderDesc` type in monarch-gpu to support compute and mesh shaders alongside the existing vertex/fragment graphics pipeline. This should be implemented as an enum-based design to properly represent the different shader pipeline types while maintaining type safety and ergonomic APIs.

## Context

The current `ShaderDesc` struct (in `crates/gpu/src/types/compound.rs:193-199`) is hardcoded for graphics shaders with fixed `vertex_shader` and `fragment_shader` fields. Modern Vulkan applications require support for:

1. **Compute shaders** - For general purpose GPU computing, often used for physics, post-processing, and data manipulation
2. **Mesh shaders** - Modern geometry pipeline replacement for vertex/geometry shaders (Vulkan 1.3+ feature)

The existing architecture shows strong patterns around:
- Zero-cost abstractions with compile-time polymorphism
- Type-safe resource management with generational handles
- Declarative composition over imperative control
- Explicit lifecycle management

## Acceptance Criteria

1. **Enum-based ShaderDesc**: Convert `ShaderDesc` from a struct to an enum with variants:
   - `Graphics { vertex_shader, fragment_shader, graphics_state, bind_groups }`
   - `Compute { compute_shader, bind_groups }`
   - `Mesh { task_shader, mesh_shader, fragment_shader, graphics_state, bind_groups }`

2. **Maintain API Compatibility**: Existing graphics shader creation should continue working with minimal changes

3. **Resource Management**: Ensure the new enum works correctly with the existing `Handle<Shader>` system

4. **Backend Integration**: Update Vulkan backend to properly handle the new shader types

5. **Usage Validation**: Add compile-time or runtime validation to ensure appropriate shader stages are used together

## Implementation Notes

### Current ShaderDesc Structure
```rust
pub struct ShaderDesc {
    pub debug_name:      Option<String>,
    pub vertex_shader:   ShaderEntry,
    pub fragment_shader: ShaderEntry,
    pub bind_groups:     Vec<Handle<BindGroupLayout>>,
    pub graphics_state:  GraphicsStateDesc,
}
```

### Suggested Enum Designs

#### ShaderDesc Enum
```rust
#[derive(Debug, Clone, PartialEq)]
pub enum ShaderDesc {
    Graphics {
        debug_name:      Option<String>,
        vertex_shader:   ShaderEntry,
        fragment_shader: ShaderEntry,
        bind_groups:     Vec<Handle<BindGroupLayout>>,
        graphics_state:  GraphicsStateDesc,
    },
    Compute {
        debug_name:     Option<String>,
        compute_shader: ShaderEntry,
        bind_groups:    Vec<Handle<BindGroupLayout>>,
    },
    Mesh {
        debug_name:      Option<String>,
        task_shader:     Option<ShaderEntry>, // Task shaders are optional
        mesh_shader:     ShaderEntry,
        fragment_shader: ShaderEntry,
        bind_groups:     Vec<Handle<BindGroupLayout>>,
        graphics_state:  GraphicsStateDesc,
    },
}
```

#### DrawDesc Enum
```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DrawDesc {
    Graphics {
        shader:        Handle<Shader>,
        triangles:     u32,
        vertex_offset: u32,
        index_offset:  u32,
        vertex_buffer: Option<Handle<Buffer>>,
        index_buffer:  Option<Handle<Buffer>>,
    },
    Mesh {
        shader:     Handle<Shader>,
        workgroups: [u32; 3],
    },
}
```

#### ComputeDispatchDesc Struct (for Frame::dispatch_compute)
```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComputeDispatchDesc {
    pub shader:     Handle<Shader>,
    pub workgroups: [u32; 3],
}
```

### Key Considerations

1. **ShaderStage Updates**: The `ShaderStage` enum (in primitives) may need new variants for `TASK_SHADER` and `MESH_SHADER`

2. **Graphics State**: Only graphics and mesh pipelines need `GraphicsStateDesc` - compute shaders don't use rasterization state

3. **Backend Compatibility**: Vulkan implementation in `crates/gpu/src/vulkan/` will need updates to handle pipeline creation for different shader types

4. **Feature Detection**: Mesh shaders require Vulkan 1.3+ or specific extensions - consider feature detection in device capabilities

5. **Draw Commands**: 
   - Convert `DrawDesc` (compound.rs:290-297) to enum with `Graphics` and `Mesh` variants
   - Add `dispatch_compute()` method to `Frame` trait for compute shader execution (outside render passes)
   - Mesh shaders use existing `PassRenderer::draw()` interface but with different draw commands

### Files to Update

- `crates/gpu/src/types/compound.rs` - Main ShaderDesc definition and DrawDesc enum conversion
- `crates/gpu/src/types/primitives.rs` - Potentially add new ShaderStage variants (TASK_SHADER, MESH_SHADER)
- `crates/gpu/src/monarch.rs` - Add `dispatch_compute()` method to Frame trait
- `crates/gpu/src/vulkan/resource_manager.rs` - Backend shader creation logic for all pipeline types
- `crates/gpu/src/vulkan/pass_renderer.rs` - Update draw implementation to handle DrawDesc enum
- `crates/gpu/src/vulkan/frame.rs` - Implement compute dispatch functionality
- Examples using ShaderDesc and DrawDesc - Update to new enum syntax

### Testing Requirements

- Unit tests for ShaderDesc and DrawDesc enum variants and validation
- Integration tests for compute shader dispatch using new Frame::dispatch_compute() method
- Update existing graphics shader tests to use new DrawDesc::Graphics enum syntax
- Add mesh shader tests if device supports the feature
- Verify backward compatibility for existing triangle and texture examples

## Performance Considerations

This change should maintain zero-cost abstraction properties:
- Enum discrimination should optimize away at compile time for known shader types
- No runtime overhead should be introduced for existing graphics pipeline usage
- Memory layout should remain efficient for the common case

## Dependencies

- Familiarity with current Vulkan backend implementation
- Understanding of Vulkan compute and mesh shader pipeline creation
- Knowledge of the existing resource handle system
