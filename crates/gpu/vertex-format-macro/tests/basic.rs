use monarch_vertex_format_macro::VertexFormat;
use monarch_vertex_format_traits::VertexFormat as VertexFormatTrait;
use monarch_gpu::types::rendering::ImageFormat;

#[derive(VertexFormat, Copy, Clone)]
struct SimpleVertex {
    #[vertex(location = 0)]
    position: [f32; 3],
    #[vertex(location = 1)]
    color: [f32; 4],
}

#[derive(VertexFormat, Copy, Clone)]
struct ComplexVertex {
    #[vertex(location = 0)]
    position: [f32; 3],
    #[vertex(location = 1)]
    normal: [f32; 3],
    #[vertex(location = 2)]
    tangent: [f32; 4],
    #[vertex(location = 3)]
    uv0: [f32; 2],
    #[vertex(location = 4)]
    uv1: [f32; 2],
    #[vertex(location = 5, normalized = true)]
    color: [u8; 4],
}

#[test]
fn test_simple_vertex_attributes() {
    assert_eq!(SimpleVertex::ATTRIBUTES.len(), 2);
    
    // Check position attribute
    let pos_attr = &SimpleVertex::ATTRIBUTES[0];
    assert_eq!(pos_attr.location, 0);
    assert_eq!(pos_attr.offset, 0);
    assert_eq!(pos_attr.format, ImageFormat::R32G32B32Float);
    
    // Check color attribute  
    let color_attr = &SimpleVertex::ATTRIBUTES[1];
    assert_eq!(color_attr.location, 1);
    assert_eq!(color_attr.offset, 12); // 3 * f32 = 12 bytes
    assert_eq!(color_attr.format, ImageFormat::R32G32B32A32Float);
}

#[test]
fn test_vertex_stride() {
    assert_eq!(SimpleVertex::stride(), std::mem::size_of::<SimpleVertex>() as u32);
    assert_eq!(ComplexVertex::stride(), std::mem::size_of::<ComplexVertex>() as u32);
}

#[test]
fn test_binding_descriptor() {
    let binding = SimpleVertex::binding_desc();
    assert_eq!(binding.stride, SimpleVertex::stride());
    assert_eq!(binding.attributes.len(), 2);
    
    // Verify attributes match our expectations
    assert_eq!(binding.attributes[0].offset, 0);
    assert_eq!(binding.attributes[0].format, ImageFormat::R32G32B32Float);
    
    assert_eq!(binding.attributes[1].offset, 12);
    assert_eq!(binding.attributes[1].format, ImageFormat::R32G32B32A32Float);
}

#[test]
fn test_complex_vertex_layout() {
    assert_eq!(ComplexVertex::ATTRIBUTES.len(), 6);
    
    // Verify locations are correct
    let locations: Vec<u32> = ComplexVertex::ATTRIBUTES.iter().map(|a| a.location).collect();
    assert_eq!(locations, vec![0, 1, 2, 3, 4, 5]);
    
    // Verify position offset
    assert_eq!(ComplexVertex::ATTRIBUTES[0].offset, 0);
    
    // Verify color attribute (last one) has u8 format
    let color_attr = &ComplexVertex::ATTRIBUTES[5];
    assert_eq!(color_attr.format, ImageFormat::R8G8B8A8Unorm);
}

#[test]
fn test_vertex_trait_bounds() {
    // This test ensures our generated implementations have the right trait bounds
    fn check_vertex_format<T: VertexFormatTrait>() {}
    
    check_vertex_format::<SimpleVertex>();
    check_vertex_format::<ComplexVertex>();
    
    // Test Send + Sync bounds (required for GPU usage)
    fn check_send_sync<T: Send + Sync>() {}
    
    check_send_sync::<SimpleVertex>();
    check_send_sync::<ComplexVertex>();
}