use monarch_gpu::*;

#[test] 
fn test_texture_desc_ash_style() {
    // AIDEV-NOTE: This demonstrates the ash-style API - no .build() needed!
    let texture_desc = TextureDesc::default()
        .debug_name("my_texture")  // &str -> Option<String> via Into
        .dimensions([1024, 1024, 1])
        .mip_levels(4)
        .format(ImageFormat::R8G8B8A8Unorm)
        .usage(ImageUsage::Sampled | ImageUsage::TransferDst);
    
    assert_eq!(texture_desc.debug_name.as_deref(), Some("my_texture"));
    assert_eq!(texture_desc.dimensions, [1024, 1024, 1]);
    assert_eq!(texture_desc.mip_levels, 4);
    assert_eq!(texture_desc.format, ImageFormat::R8G8B8A8Unorm);
    assert_eq!(texture_desc.usage, ImageUsage::Sampled | ImageUsage::TransferDst);
}

#[test]
fn test_buffer_desc_ash_style() {
    let buffer_desc = BufferDesc::default()
        .debug_name("vertex_buffer")
        .size(1024)
        .usage(BufferUsage::Vertex | BufferUsage::TransferDst)
        .location(MemoryLocation::GpuOnly);
    
    assert_eq!(buffer_desc.debug_name.as_deref(), Some("vertex_buffer"));
    assert_eq!(buffer_desc.size, 1024);
    assert_eq!(buffer_desc.usage, BufferUsage::Vertex | BufferUsage::TransferDst);
    assert_eq!(buffer_desc.location, MemoryLocation::GpuOnly);
}

#[test]
fn test_sampler_desc_ash_style() {
    let sampler_desc = SamplerDesc::default()
        .debug_name("linear_sampler")
        .mag_filter(Filter::Linear)
        .min_filter(Filter::Linear)
        .wrap_mode(WrapMode::Repeat)
        .enable_anisotropy(true);
    
    assert_eq!(sampler_desc.debug_name.as_deref(), Some("linear_sampler"));
    assert_eq!(sampler_desc.mag_filter, Filter::Linear);
    assert_eq!(sampler_desc.min_filter, Filter::Linear);
    assert_eq!(sampler_desc.wrap_mode, WrapMode::Repeat);
    assert_eq!(sampler_desc.enable_anisotropy, true);
}

#[test] 
fn test_partial_configuration() {
    // Test that we can partially configure and defaults work
    let texture_desc = TextureDesc::default()
        .dimensions([512, 512, 1])
        .format(ImageFormat::R8G8B8A8Unorm);
    
    // debug_name should be None (default)
    assert_eq!(texture_desc.debug_name, None);
    assert_eq!(texture_desc.dimensions, [512, 512, 1]);
    assert_eq!(texture_desc.format, ImageFormat::R8G8B8A8Unorm);
    // Other fields should have their defaults
}

#[test]
fn test_method_chaining_flexibility() {
    // Test that we can chain in any order and store intermediate results
    let base_texture = TextureDesc::default()
        .format(ImageFormat::R8G8B8A8Unorm)
        .usage(ImageUsage::Sampled);
    
    let small_texture = base_texture.clone()
        .dimensions([256, 256, 1])
        .debug_name("small");
    
    let large_texture = base_texture
        .dimensions([2048, 2048, 1])
        .debug_name("large")
        .mip_levels(8);
    
    assert_eq!(small_texture.dimensions, [256, 256, 1]);
    assert_eq!(large_texture.dimensions, [2048, 2048, 1]);
    assert_eq!(large_texture.mip_levels, 8);
}