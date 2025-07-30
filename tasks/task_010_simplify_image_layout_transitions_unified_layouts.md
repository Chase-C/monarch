# Task: Simplify Image Layout Transitions Using VK_KHR_unified_image_layouts

## Objective

Simplify the image layout transition functionality in monarch-gpu by leveraging the VK_KHR_unified_image_layouts Vulkan extension. This extension allows widespread use of VK_IMAGE_LAYOUT_GENERAL for most image operations, significantly reducing the complexity of layout transitions while maintaining performance.

## Context

The current implementation has a comprehensive but complex barrier system with 40+ different `BarrierDependency` variants, each mapping to specific Vulkan layouts and access patterns. While this provides fine-grained control, it creates significant complexity for developers who must manually manage detailed layout transitions between different usage scenarios.

The VK_KHR_unified_image_layouts extension addresses this by making VK_IMAGE_LAYOUT_GENERAL performant across most operations, effectively making "layouts all identical" for most drivers. This allows applications to use a single layout for most scenarios, dramatically simplifying synchronization.

## Success Criteria

- [ ] Extension support detection and feature flag checking for `unifiedImageLayouts`
- [ ] Simplified barrier API that defaults to `VK_IMAGE_LAYOUT_GENERAL` when extension is available
- [ ] Backward compatibility maintained for systems without the extension
- [ ] Updated texture example demonstrating simplified barrier usage
- [ ] Performance validation showing no regression in layout transition performance
- [ ] Reduced barrier code complexity while preserving safety guarantees

## Key Considerations

- **Extension Availability**: The extension is optional - implementation must gracefully fall back to current detailed layout system when unavailable
- **Performance**: Verify that VK_IMAGE_LAYOUT_GENERAL performance matches specialized layouts on supported hardware
- **Safety**: Maintain all existing synchronization guarantees while simplifying the API surface
- **Compatibility**: Preserve existing barrier functionality for applications that need fine-grained control

## Starting Points

- **Current barrier implementation**: `crates/gpu/src/vulkan/frame.rs:insert_barriers()` handles the complex barrier translation
- **BarrierDependency mapping**: `crates/gpu/src/vulkan/conversion.rs:543-796` contains comprehensive dependency to layout mapping
- **Example usage**: `crates/gpu/examples/texture.rs` shows current barrier complexity with multiple layout transitions
- **Extension detection**: Need to add to Vulkan device capabilities checking in renderer initialization

## Related Work

- **VK_KHR_unified_image_layouts specification**: https://github.com/KhronosGroup/Vulkan-Docs/blob/main/proposals/VK_KHR_unified_image_layouts.adoc
- **Similar simplification patterns**: Look at how other graphics APIs handle image layout abstraction

## Non-Goals

- **Complete elimination of specialized layouts**: Some layouts like VK_IMAGE_LAYOUT_UNDEFINED still serve specific purposes
- **Breaking changes to existing API**: The simplification should be additive/optional, not replace existing functionality
- **Video-specific optimization**: The `unifiedImageLayoutsVideo` feature flag is out of scope for this task

## Implementation Approach

1. **Extension Detection**: Add VK_KHR_unified_image_layouts to device extension checking and store feature flags
2. **Simplified Barrier API**: Create optional simplified barrier descriptors that default to GENERAL layout when extension is available
3. **Smart Layout Selection**: Implement logic to choose between GENERAL and specialized layouts based on extension availability and usage context
4. **Example Updates**: Update texture example to demonstrate simplified usage while maintaining compatibility path
5. **Testing**: Ensure both extension-enabled and fallback paths work correctly