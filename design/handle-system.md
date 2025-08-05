# Monarch GPU Handle System Design

The Monarch GPU handle system provides zero-cost resource management by embedding backend-specific data directly into strongly-typed handles. This eliminates lookup overhead and lock contention while maintaining type safety and multi-backend compatibility.

## Core Architecture

### Handle Structure

```rust
pub struct Handle<T: Resource> {
    data: T::HandleData,
    _phantom: PhantomData<T>,
}

trait Resource {
    type HandleData: Copy + Send + Sync + 'static;
}
```

Handles embed backend-specific data directly, eliminating indirection. The `Resource` trait allows each type to define optimal storage:

| Resource | Size | HandleData Content |
|----------|------|-------------------|
| Buffer | 8 bytes | `u64` (vk::Buffer) |
| Semaphore | 8 bytes | `u64` (vk::Semaphore) |
| BindGroupLayout | 8 bytes | `u64` (vk::DescriptorSetLayout) |
| Texture | 16 bytes | `[u64; 2]` (image_view, image) |
| BindGroup | 16 bytes | `[u64; 2]` (descriptor_set, descriptor_pool) |
| Shader | 16 bytes | `[u64; 2]` (pipeline, pipeline_layout) |

### Backend Conversions

Zero-cost trait implementations provide direct access to Vulkan objects:

```rust
impl From<Handle<Buffer>> for vk::Buffer {
    #[inline(always)]
    fn from(handle: Handle<Buffer>) -> Self {
        vk::Buffer::from_raw(handle.data())
    }
}

// Multi-object resources support multiple conversions
impl From<Handle<Texture>> for vk::ImageView { /* primary */ }
impl From<Handle<Texture>> for vk::Image { /* secondary */ }
```

## Storage Architecture

### Hot/Cold Data Separation

**Hot data** (stored in handles):
- Vulkan object handles for binding operations
- Data accessed in render loops

**Cold data** (stored in DashMap metadata):
- Memory allocations (custom allocator)
- Debug names
- Creation parameters
- Destruction cleanup info

```rust
pub(crate) struct VulkanResources {
    buffers: DashMap<u64, BufferMetadata>,
    textures: DashMap<u64, TextureMetadata>,
    // ... other metadata maps
}

pub(crate) struct BufferMetadata {
    allocation: Option<Allocation>,
    size: u64,
    debug_name: Option<String>,
}
```

### Lock-Free Access

- **Hot path operations** (binding, barriers) use handle data directly with no synchronization
- **Cold operations** (creation, destruction) use DashMap for thread-safe metadata access
- **No lock contention** on frequently accessed resources

## Resource Management

### Creation Pattern

```rust
fn create_buffer(&mut self, desc: &BufferDesc) -> Result<Handle<Buffer>, Error> {
    // Create Vulkan object
    let buffer = unsafe { device.create_buffer(&create_info, None)? };
    
    // Store metadata with handle as key
    let handle = Handle::new(buffer.as_raw());
    self.resources.buffers.insert(handle.data(), BufferMetadata { /* ... */ });
    
    Ok(handle)
}
```

### Multi-Object Resources

Complex resources store multiple Vulkan objects in handle arrays:

```rust
// Texture creation
let handle = Handle::new([image_view.as_raw(), image.as_raw()]);
self.resources.textures.insert(
    handle.data()[0], // Use primary (image_view) as key
    TextureMetadata { sampler, allocation, /* ... */ }
);

// Usage - type system determines conversion
let image_view: vk::ImageView = texture_handle.into();
let image: vk::Image = texture_handle.into();
```

### Destruction

Resources are destroyed by consuming the handle and cleaning up metadata:

```rust
pub fn destroy_buffer(&mut self, handle: Handle<Buffer>) {
    if let Some((_, meta)) = self.resources.buffers.remove(&handle.data()) {
        // Clean up allocation, destroy Vulkan object
        unsafe { self.device.destroy_buffer(handle.into(), None); }
    }
}
```

## Design Constraints

### Handle Reuse Risk

Using raw u64 values creates potential for handle reuse after destruction. Mitigated by:
- 64-bit address space makes collisions extremely unlikely
- Vulkan validation layers catch invalid handle usage
- Debug builds can add handle validation

### Memory Layout

- `#[repr(transparent)]` ensures handles have same layout as their data
- Compile-time size assertions verify expected handle sizes
- Cache alignment considerations for handle arrays

### Thread Safety

- Handles are `Copy + Send + Sync` - can be freely shared between threads
- Backend objects (Vulkan handles) are inherently thread-safe
- Metadata access through DashMap provides lock-free concurrency

## Backend Integration

### Vulkan Specifics

- Direct storage of `vk::Handle::as_raw()` values
- Conversion back via `vk::Handle::from_raw()`
- Integration with custom memory allocator
- Support for timeline and binary semaphores

### Multi-Backend Design

The `Resource::HandleData` pattern supports different backends:

```rust
// Vulkan backend
impl Resource for Buffer {
    type HandleData = u64; // vk::Buffer
}

// Hypothetical D3D12 backend  
impl Resource for Buffer {
    type HandleData = u64; // ID3D12Resource pointer
}
```

## Performance Characteristics

### Memory Usage

- Compact handle sizes optimize cache usage
- Better cache locality with more handles per cache line
- Reduced memory pressure in handle-heavy scenarios

### CPU Performance

- Zero lock contention in render loops
- Direct Vulkan handle access with no indirection
- Eliminated lookup overhead

### Scalability

- Lock-free metadata operations scale with CPU cores
- No serialization bottlenecks on resource access
- Concurrent resource creation/destruction

## Usage Examples

### Basic Resource Operations

```rust
// Creation
let buffer = resource_manager.create_buffer(&BufferDesc { /* ... */ })?;
let texture = resource_manager.create_texture(&TextureDesc { /* ... */ })?;

// Usage in render loop (zero overhead)
unsafe {
    device.cmd_bind_vertex_buffers(cmd, 0, &[buffer.into()], &[0]);
    device.cmd_pipeline_barrier(cmd, /* ... */, &[ImageBarrier {
        image: texture.into(),
        /* ... */
    }]);
}

// Cleanup (consumes handle)
resource_manager.destroy_buffer(buffer);
```

### Bind Group Creation

Samplers stored in texture metadata are looked up during bind group creation:

```rust
let sampler = self.resources.textures
    .get(&texture_handle.data()[0])  // Use primary handle as key
    .and_then(|meta| meta.sampler)
    .unwrap_or(vk::Sampler::null());

let image_info = vk::DescriptorImageInfo {
    sampler,
    image_view: texture_handle.into(),
    image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
};
```