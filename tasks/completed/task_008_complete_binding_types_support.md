# Task: Complete Binding Types Support in Resource Manager

## Objective
Extend the resource manager's `create_bind_group` method to support all available binding types, not just storage buffers. Currently only `StorageBuffer` is implemented, but the system needs to support all 9 binding types defined in the `Binding` enum for full GPU resource binding functionality.

## Context
The resource manager in `crates/gpu/src/vulkan/resource_manager.rs` contains a `create_bind_group` method that creates Vulkan descriptor sets. Currently, it only handles `StorageBuffer` bindings (lines 186-201 and 209-217), with all other binding types returning "Binding type not yet implemented" error.

The `Binding` enum (in `crates/gpu/src/types/compound.rs` lines 162-172) defines 9 binding types:
- **Buffer-based**: `UniformTexelBuffer`, `StorageTexelBuffer`, `UniformBuffer`, `StorageBuffer` (implemented)
- **Texture-based**: `Sampler`, `CombinedImageSampler`, `SampledImage`, `StorageImage`, `InputAttachment`

Infrastructure is already in place:
- Vulkan descriptor type conversions exist in `conversion.rs`
- `texture.rs` example demonstrates `CombinedImageSampler` usage
- Resource storage for buffers and textures is implemented

## Acceptance Criteria
- [ ] All 9 binding types from the `Binding` enum are supported in `create_bind_group`
- [ ] Buffer-based bindings (`UniformTexelBuffer`, `StorageTexelBuffer`, `UniformBuffer`) create appropriate `vk::DescriptorBufferInfo` structures
- [ ] Texture-based bindings create appropriate `vk::DescriptorImageInfo` structures with correct image views and samplers
- [ ] `Sampler` binding handles texture sampler only (no image view)
- [ ] `CombinedImageSampler` binding handles both image view and sampler
- [ ] `SampledImage` and `StorageImage` bindings handle image view only (no sampler)
- [ ] `InputAttachment` binding handles image view for input attachments
- [ ] All `WriteDescriptorSet` structures are created with correct descriptor types
- [ ] Error handling maintains same pattern as existing `StorageBuffer` implementation
- [ ] No breaking changes to existing `StorageBuffer` functionality

## Implementation Guide

### File Structure
- Modify: `crates/gpu/src/vulkan/resource_manager.rs`
- Specifically update the `create_bind_group` method (lines ~180-230)

### Implementation Steps

1. **Extend buffer info collection (lines 182-202)**
   - Add support for `UniformTexelBuffer`, `StorageTexelBuffer`, `UniformBuffer`
   - Follow same pattern as `StorageBuffer` for buffer info creation
   - Maintain single resource read lock for all buffer-based bindings

2. **Add image info collection**
   - Create new `image_infos` vector for texture-based bindings
   - Handle `Sampler`, `CombinedImageSampler`, `SampledImage`, `StorageImage`, `InputAttachment`
   - Extract image views and samplers from texture resources
   - Handle cases where samplers may or may not be present

3. **Update WriteDescriptorSet creation (lines 205-217)**
   - Extend match statement to handle all binding types
   - Use appropriate info arrays (`buffer_info` vs `image_info`)
   - Set correct `descriptor_type` for each binding variant

### Code Specifications

#### Buffer Info Collection Pattern
```rust
// Add to existing buffer_infos collection loop
types::Binding::UniformBuffer(buffer_handle) |
types::Binding::UniformTexelBuffer(buffer_handle) |
types::Binding::StorageTexelBuffer(buffer_handle) => {
    // Same pattern as StorageBuffer
    let buffer = resources.buffers.get(buffer_handle.key)
        .ok_or("Unable to find buffer for bind group")?;
    
    buffer_infos.push(vk::DescriptorBufferInfo {
        buffer: buffer.buffer,
        offset: 0,
        range: vk::WHOLE_SIZE,
    });
}
```

#### Image Info Collection Pattern
```rust
// New image_infos collection loop
let mut image_infos = Vec::new();
{
    let resources = self.device.resources.read().unwrap();
    for binding in bind_group_desc.bindings.iter() {
        match binding {
            types::Binding::Sampler(texture_handle) |
            types::Binding::CombinedImageSampler(texture_handle) |
            types::Binding::SampledImage(texture_handle) |
            types::Binding::StorageImage(texture_handle) |
            types::Binding::InputAttachment(texture_handle) => {
                let texture = resources.textures.get(texture_handle.key)
                    .ok_or("Unable to find texture for bind group")?;
                
                image_infos.push(vk::DescriptorImageInfo {
                    sampler: match binding {
                        types::Binding::Sampler(_) | types::Binding::CombinedImageSampler(_) => 
                            texture.sampler.unwrap_or(vk::Sampler::null()),
                        _ => vk::Sampler::null(),
                    },
                    image_view: match binding {
                        types::Binding::Sampler(_) => vk::ImageView::null(),
                        _ => texture.image_view,
                    },
                    image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, // Default for most cases
                });
            }
            _ => {}, // Skip non-texture bindings in this loop
        }
    }
}
```

#### WriteDescriptorSet Extension Pattern
```rust
// Extend existing match in write_descriptor_sets creation
match binding {
    types::Binding::StorageBuffer(_) => /* existing implementation */,
    types::Binding::UniformBuffer(_) => vk::WriteDescriptorSet::default()
        .dst_set(descriptor_set)
        .dst_binding(binding_index as u32)
        .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
        .buffer_info(&buffer_infos[buffer_index..=buffer_index]),
    types::Binding::CombinedImageSampler(_) => vk::WriteDescriptorSet::default()
        .dst_set(descriptor_set)
        .dst_binding(binding_index as u32)
        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
        .image_info(&image_infos[image_index..=image_index]),
    // ... continue for all types
}
```

### Integration Points
- Use existing `binding.get_type().into()` pattern for descriptor pool creation
- Maintain existing error handling and resource access patterns
- Ensure compatibility with existing `texture.rs` example
- Follow existing AIDEV-NOTE patterns for inline documentation

## Testing Requirements
- [ ] Verify `texture.rs` example continues to work (tests `CombinedImageSampler`)
- [ ] Create test cases for buffer-based bindings (`UniformBuffer`, `UniformTexelBuffer`, `StorageTexelBuffer`)
- [ ] Test image-only bindings (`SampledImage`, `StorageImage`, `InputAttachment`)
- [ ] Test sampler-only binding (`Sampler`)
- [ ] Verify error handling for missing textures/buffers
- [ ] Ensure no regressions in existing compute shader examples

## Out of Scope
- Modifying the `Binding` enum or `BindingType` enum
- Adding new resource types beyond existing `Buffer` and `Texture`
- Changing the Vulkan conversion implementations
- Modifying bind group layout creation logic
- Performance optimizations or caching mechanisms

## Dependencies
- Existing Vulkan resource types (`VkBuffer`, `VkTexture`)
- Vulkan conversion implementations in `conversion.rs`
- Resource storage in `VulkanResources`

## Performance Considerations
- Maintain single resource read lock pattern where possible
- Consider index tracking for buffer vs image info arrays
- Ensure minimal allocations for descriptor info vectors

## Completion Details

**PR**: #8 - https://github.com/Chase-C/monarch/pull/8
**Completed**: 2025-01-29
**Implemented by**: Claude Code

### Implementation Notes
- Successfully implemented all 9 binding types from the `Binding` enum in the `create_bind_group` method
- Used efficient dual-collection approach with separate `buffer_infos` and `image_infos` vectors to minimize resource lock contention
- Implemented iterator-based descriptor set creation for clean, maintainable code
- All acceptance criteria met without breaking existing `StorageBuffer` functionality
- Fixed test compilation errors discovered during implementation (missing `bind_groups` field in test descriptors)

### Follow-up Tasks
- Consider adding integration tests for each binding type variant to validate GPU resource binding
- Performance profiling of descriptor set creation with multiple binding types
- Documentation examples showing usage patterns for different binding combinations

### Lessons Learned
- Iterator-based approach proved more elegant than manual index tracking for dual vector management
- Test compilation issues revealed that the `bind_groups` field was recently added to descriptor structs but tests weren't updated
- Vulkan descriptor type conversions were already well-established, making implementation straightforward