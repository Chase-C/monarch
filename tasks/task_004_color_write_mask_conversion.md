# Task 004: Color Write Mask Conversion and Blending Improvements

## Objective

Implement proper color write mask conversion from the monarch-gpu `u8` representation to Vulkan `ColorComponentFlags` and enhance the overall blending state handling to support fine-grained color channel control.

## Context

During Task 001 implementation, the color write mask conversion was simplified from the original `attachment.color_write_mask.into()` to a hardcoded `vk::ColorComponentFlags::RGBA` due to a missing conversion trait. This limits blending flexibility and prevents applications from controlling which color channels are written during rendering operations.

Color write masks are important for:
- Advanced blending techniques (e.g., writing only to specific channels)
- Multi-target rendering with selective channel updates
- Optimization by skipping unnecessary channel writes
- Complex compositing and post-processing effects

The current implementation forces all color channels (RGBA) to be writable, removing user control over this important rendering feature.

## Acceptance Criteria

1. **Proper Color Write Mask Conversion**:
   - Implement conversion from `u8` bit flags to `vk::ColorComponentFlags`
   - Support individual channel control (R, G, B, A)
   - Maintain backward compatibility with existing code
   - Handle invalid/unsupported flag combinations gracefully

2. **Enhanced Blending Support**:
   - Restore full color write mask functionality in graphics pipelines
   - Support per-attachment color write masks in multi-target rendering
   - Ensure mesh shader pipelines also respect color write masks
   - Validate color write mask compatibility with blend state

3. **Bit Flag Definition and Documentation**:
   - Define clear bit flag constants for color components
   - Document expected bit patterns and combinations
   - Provide helper functions or macros for common combinations
   - Add validation for invalid bit patterns

4. **Testing and Validation**:
   - Unit tests for all conversion combinations
   - Integration tests showing selective channel writing
   - Validation that hardware limits are respected
   - Performance tests ensuring no conversion overhead

5. **API Ergonomics**:
   - Consider adding enum-based color write mask API as alternative to bit flags
   - Provide constants for common write mask combinations
   - Ensure type safety and clear error messages
   - Maintain zero-cost abstraction principles

## Implementation Notes

### Current Issue Location

The problematic code is in `crates/gpu/src/vulkan/resource_manager.rs` around line 690:

```rust
// Current simplified implementation
color_write_mask: vk::ColorComponentFlags::RGBA,

// Should be restored to:
color_write_mask: attachment.color_write_mask.into(),
```

### Bit Flag Mapping

The `u8` color write mask should map to Vulkan flags as follows:

```rust
// Expected bit flag layout (following Vulkan convention)
const COLOR_COMPONENT_R: u8 = 0x1; // VK_COLOR_COMPONENT_R_BIT
const COLOR_COMPONENT_G: u8 = 0x2; // VK_COLOR_COMPONENT_G_BIT  
const COLOR_COMPONENT_B: u8 = 0x4; // VK_COLOR_COMPONENT_B_BIT
const COLOR_COMPONENT_A: u8 = 0x8; // VK_COLOR_COMPONENT_A_BIT
```

### Conversion Implementation

```rust
impl From<u8> for vk::ColorComponentFlags {
    fn from(mask: u8) -> Self {
        let mut flags = vk::ColorComponentFlags::empty();
        
        if mask & 0x1 != 0 { flags |= vk::ColorComponentFlags::R; }
        if mask & 0x2 != 0 { flags |= vk::ColorComponentFlags::G; }
        if mask & 0x4 != 0 { flags |= vk::ColorComponentFlags::B; }
        if mask & 0x8 != 0 { flags |= vk::ColorComponentFlags::A; }
        
        flags
    }
}
```

### Alternative Enum-Based API

Consider providing an ergonomic enum alternative:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorWriteMask {
    None,
    R,
    G, 
    B,
    A,
    RG,
    RGB,
    RGBA,
    // ... other combinations
}

impl From<ColorWriteMask> for u8 {
    fn from(mask: ColorWriteMask) -> Self {
        match mask {
            ColorWriteMask::None => 0x0,
            ColorWriteMask::R    => 0x1,
            ColorWriteMask::G    => 0x2,
            ColorWriteMask::B    => 0x4,
            ColorWriteMask::A    => 0x8,
            ColorWriteMask::RG   => 0x3,
            ColorWriteMask::RGB  => 0x7,
            ColorWriteMask::RGBA => 0xF,
        }
    }
}
```

### Files to Update

- `crates/gpu/src/types/compound.rs` - Add color write mask constants and documentation
- `crates/gpu/src/vulkan/conversion.rs` - Add `From<u8>` implementation for `vk::ColorComponentFlags`
- `crates/gpu/src/vulkan/resource_manager.rs` - Restore proper conversion in both graphics and mesh pipeline creation
- `crates/gpu/src/types/primitives.rs` - Consider adding enum-based API
- `crates/gpu/examples/` - Add example demonstrating selective color channel writing

### Testing Requirements

- **Unit Tests**: Test all 16 possible bit flag combinations (0x0 to 0xF)
- **Validation Tests**: Ensure invalid bits (> 0xF) are handled appropriately
- **Integration Tests**: Create rendering test that writes to specific channels only
- **Performance Tests**: Verify conversion has zero runtime cost in release builds
- **Compatibility Tests**: Ensure existing code continues to work with RGBA default

### Example Usage

```rust
// Using bit flags
let blend_attachment = BlendAttachment {
    color_write_mask: 0x7, // RGB only, no alpha
    // ... other fields
};

// Using potential enum API
let blend_attachment = BlendAttachment {
    color_write_mask: ColorWriteMask::RGB.into(),
    // ... other fields
};

// In shader, only RGB channels will be written, alpha preserved
```

## Performance Considerations

- Conversion should compile to zero-cost bit manipulation
- No runtime overhead compared to hardcoded RGBA flags
- Consider using `const fn` for compile-time conversion where possible
- Validate that compiler optimizes bit flag operations efficiently

## Dependencies

- Understanding of Vulkan color component flag semantics
- Knowledge of bit manipulation and flag handling patterns
- Familiarity with Rust trait implementation and conversion patterns
- Completed graphics and mesh pipeline infrastructure from previous tasks

## Documentation Updates

- Document color write mask bit flag layout and meanings
- Provide examples of common color write mask patterns
- Explain relationship between color write masks and blending operations
- Add performance notes about selective channel writing

## Backward Compatibility

- Existing code using default `GraphicsStateDesc` should continue to work
- Default color write mask should be RGBA (0xF) for maximum compatibility
- No breaking changes to existing public APIs
- Consider deprecation path if introducing enum-based alternative