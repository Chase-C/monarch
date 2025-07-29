# Task: Fix Texture Example Runtime Panic and Vulkan Validation Errors

## Objective

Fix multiple critical issues in the texture example (`crates/gpu/examples/texture.rs`) that prevent it from running successfully. The example currently panics due to file path issues and has underlying Vulkan validation errors that would prevent proper texture rendering.

## Context

The texture example demonstrates loading an image from disk, uploading it as a texture to the GPU, and rendering a textured cube. However, multiple issues prevent successful execution:

1. **File Path Issue**: The example uses a relative path `"examples/assets/crate.jpg"` that only works when run from the gpu crate directory, not from the workspace root
2. **Vulkan Validation Error**: Missing `array_layers` parameter in image creation causes Vulkan validation layer error: `vkCreateImage(): pCreateInfo->arrayLayers is zero`
3. **Unused Bind Group**: The texture bind group is created but not passed to the draw call
4. **Architecture**: This is the only example that loads external assets, making it different from other examples

The current command `cargo run -p monarch-gpu --example texture` fails with:
- From workspace root: `Failed to open image: IoError(Os { code: 2, kind: NotFound, message: "No such file or directory" })`
- From gpu crate directory: Vulkan validation error and texture creation failure

## Acceptance Criteria

- [ ] Texture example runs successfully from workspace root using `cargo run -p monarch-gpu --example texture`
- [ ] No Vulkan validation errors during execution
- [ ] Texture is properly loaded, uploaded, and rendered on the cube
- [ ] All created resources are properly bound and used
- [ ] Example follows established patterns for asset loading in Rust projects
- [ ] Window displays a rotating textured cube without errors

## Implementation Guide

### File Structure
- Modify `crates/gpu/examples/texture.rs` (asset path and bind group usage)
- Modify `crates/gpu/src/vulkan/resource_manager.rs` (array layers fix)

### Implementation Steps

1. **Fix Asset Path Resolution**
   - Replace hardcoded relative path with robust path resolution
   - Use `env!("CARGO_MANIFEST_DIR")` or similar to create absolute path
   - Path should work regardless of execution directory
   - Target path: `crates/gpu/examples/assets/crate.jpg`

2. **Fix Vulkan Image Creation**
   - In `resource_manager.rs`, uncomment and implement the `.array_layers()` call
   - Set array layers to 1 for 2D textures (standard for single-layer images)
   - Location: `crates/gpu/src/vulkan/resource_manager.rs` around line 649

3. **Use Created Bind Group**
   - In texture example, pass the created `bind_group` to the draw call
   - Modify `bind_groups: Vec::new()` to `bind_groups: vec![state.bind_group]`
   - Location: `crates/gpu/examples/texture.rs` around line 294

4. **Add AIDEV Anchor Comment**
   - Add `AIDEV-NOTE:` comment about texture loading pattern for future reference

### Code Specifications

**Asset Path Fix (texture.rs:159)**:
```rust
// Replace:
let image_obj = image::open("examples/assets/crate.jpg").expect("Failed to open image");

// With:
let asset_path = format!("{}/examples/assets/crate.jpg", env!("CARGO_MANIFEST_DIR"));
let image_obj = image::open(&asset_path).expect("Failed to open image");
```

**Array Layers Fix (resource_manager.rs:~649)**:
```rust
// Replace:
//.array_layers(image_desc.array_layers)

// With:
.array_layers(1)  // Standard for 2D textures
```

**Bind Group Usage (texture.rs:294)**:
```rust
// Replace:
bind_groups: Vec::new(),

// With:
bind_groups: vec![state.bind_group],
```

### Integration Points
- Ensure texture binding is compatible with shader expectations
- Verify that shader binding layout matches bind group structure
- Maintain existing Vulkan resource lifecycle patterns

## Testing Requirements

**Manual Testing**:
- Run `cargo run -p monarch-gpu --example texture` from workspace root
- Verify no console errors or panics
- Confirm window opens showing textured cube
- Test from different working directories

**Validation**:
- No Vulkan validation layer errors in debug output
- Proper GPU memory allocation and deallocation
- Texture data successfully uploaded and bound

## Out of Scope

- Changing the texture loading library (keep using `image` crate)
- Modifying the cube geometry or vertex data
- Adding new texture formats or mipmap generation
- Performance optimizations for texture loading
- Adding error recovery for missing texture files

## Dependencies

- Existing shader compilation (texture.vert.spv, texture.frag.spv must exist)
- Image asset (`crate.jpg`) must remain in current location
- No external crate additions required

## Performance Considerations

- Asset loading happens during initialization (acceptable for examples)
- No impact on render loop performance
- Memory usage remains similar to current implementation