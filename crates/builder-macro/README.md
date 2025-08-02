# Monarch Builder Macro

A custom derive macro for generating ash-style chainable builder methods for structs. This macro creates setter methods that return `Self` by value, allowing for method chaining without requiring a separate builder type or `.build()` call.

## Features

- **Ash-style API**: No `.build()` calls needed - the struct itself is the builder
- **Automatic `Into` conversions**: Fields marked with `#[builder(into)]` accept `impl Into<FieldType>`
- **Optional field support**: Special handling for `Option<T>` fields with `#[builder(into)]`
- **Field skipping**: Use `#[builder(skip)]` to exclude fields from the builder API
- **Custom setter names**: Override setter names with `#[builder(name = "custom_name")]`
- **Underscore handling**: Fields starting with `_` generate setters without the underscore

## Usage

```rust
use monarch_builder_macro::ChainableBuilder;

#[derive(Default, ChainableBuilder)]
struct TextureDesc {
    #[builder(into)]
    pub debug_name: Option<String>,
    pub dimensions: [u32; 3],
    pub mip_levels: u32,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    #[builder(skip)]
    pub internal_id: u64,
}

// Ash-style usage - no .build() needed!
let texture = TextureDesc::default()
    .debug_name("my_texture")  // &str -> Option<String> via Into
    .dimensions([1024, 1024, 1])
    .mip_levels(4)
    .format(ImageFormat::R8G8B8A8Unorm)
    .usage(ImageUsage::Sampled | ImageUsage::TransferDst);
    // internal_id is skipped, so no setter generated
```

## Attributes

### Field-level attributes

- `#[builder(into)]`: Generated setter accepts `impl Into<FieldType>`
  - For `Option<T>` fields: accepts `impl Into<T>` and wraps with `Some()`
  - For other types: accepts `impl Into<FieldType>` directly
- `#[builder(skip)]`: No setter generated for this field
- `#[builder(name = "custom_name")]`: Use custom name for the setter method

### Examples

```rust
#[derive(Default, ChainableBuilder)]
struct Config {
    #[builder(into)]
    name: String,              // .name(impl Into<String>)
    
    #[builder(into)]
    description: Option<String>, // .description(impl Into<String>) -> Some(value)
    
    #[builder(skip)]
    internal_id: u64,          // No setter generated
    
    #[builder(name = "count")]
    value: u32,                // .count(u32) instead of .value(u32)
    
    _unused: String,           // .unused(String) - underscore removed
}
```

## Comparison with Other Approaches

### vs Traditional Builders
```rust
// Traditional builder pattern
let config = ConfigBuilder::new()
    .name("test")
    .value(42)
    .build();  // Extra .build() call needed

// Ash-style (this macro)
let config = Config::default()
    .name("test")
    .value(42);  // No .build() needed!
```

### vs Struct Literals
```rust
// Struct literal - verbose for optional fields
let texture = TextureDesc {
    debug_name: Some("texture".to_string()),
    dimensions: [1024, 1024, 1],
    mip_levels: 1,
    format: ImageFormat::R8G8B8A8Unorm,
    usage: ImageUsage::Sampled,
    sampler: None,
};

// Ash-style - clean and concise
let texture = TextureDesc::default()
    .debug_name("texture")  // Auto-converts &str to Option<String>
    .dimensions([1024, 1024, 1])
    .mip_levels(1)
    .format(ImageFormat::R8G8B8A8Unorm)
    .usage(ImageUsage::Sampled);
    // sampler defaults to None
```

## Requirements

- Structs must implement `Default` (either derived or manually implemented)
- Only works with structs that have named fields
- Requires Rust 2021 edition or later

## Performance

This macro generates zero-cost abstractions. All setter methods are simple field assignments that compile away to direct struct initialization with no runtime overhead.