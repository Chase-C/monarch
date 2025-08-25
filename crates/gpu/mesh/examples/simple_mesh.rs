use monarch_mesh::{VertexFormat, MeshDesc, MeshBuilder, MeshUsage};
use monarch_gpu::types::rendering::PrimitiveTopology;

/// Example vertex format for a simple colored mesh
#[derive(VertexFormat, Debug, Clone, Copy)]
struct ColoredVertex {
    #[vertex(location = 0)]
    position: [f32; 3],
    #[vertex(location = 1)]
    color: [f32; 4],
}

/// Example vertex format for a textured mesh
#[derive(VertexFormat, Debug, Clone, Copy)]  
struct TexturedVertex {
    #[vertex(location = 0)]
    position: [f32; 3],
    #[vertex(location = 1)]
    normal: [f32; 3],
    #[vertex(location = 2)]
    uv: [f32; 2],
}

fn main() {
    println!("Monarch Mesh Examples");
    
    // Example 1: Simple triangle with colors
    let triangle = create_colored_triangle();
    println!("Created colored triangle with {} vertices", triangle.vertices.len());
    
    // Example 2: Textured quad 
    let quad = create_textured_quad();
    println!("Created textured quad with {} vertices and {} indices", 
        quad.vertices.len(), 
        quad.indices.as_ref().map(|i| i.len()).unwrap_or(0));
    
    // Example 3: Using MeshBuilder
    let builder_mesh = MeshBuilder::<ColoredVertex>::new()
        .vertices(vec![
            ColoredVertex { position: [0.0, 1.0, 0.0], color: [1.0, 0.0, 0.0, 1.0] },
            ColoredVertex { position: [-1.0, -1.0, 0.0], color: [0.0, 1.0, 0.0, 1.0] },
            ColoredVertex { position: [1.0, -1.0, 0.0], color: [0.0, 0.0, 1.0, 1.0] },
        ])
        .build();
    
    println!("Built mesh using MeshBuilder with {} vertices", builder_mesh.vertices.len());
    
    // Display vertex format information
    println!("\nColoredVertex format:");
    println!("  Stride: {} bytes", ColoredVertex::stride());
    println!("  Attributes: {}", ColoredVertex::ATTRIBUTES.len());
    for attr in ColoredVertex::ATTRIBUTES {
        println!("    Location {}: offset {} bytes, format {:?}", 
            attr.location, attr.offset, attr.format);
    }
    
    println!("\nTexturedVertex format:");
    println!("  Stride: {} bytes", TexturedVertex::stride());
    println!("  Attributes: {}", TexturedVertex::ATTRIBUTES.len());
    for attr in TexturedVertex::ATTRIBUTES {
        println!("    Location {}: offset {} bytes, format {:?}", 
            attr.location, attr.offset, attr.format);
    }
}

fn create_colored_triangle() -> MeshDesc<ColoredVertex> {
    let vertices = vec![
        ColoredVertex { 
            position: [0.0, 0.5, 0.0], 
            color: [1.0, 0.0, 0.0, 1.0] // Red
        },
        ColoredVertex { 
            position: [-0.5, -0.5, 0.0], 
            color: [0.0, 1.0, 0.0, 1.0] // Green
        },
        ColoredVertex { 
            position: [0.5, -0.5, 0.0], 
            color: [0.0, 0.0, 1.0, 1.0] // Blue
        },
    ];
    
    MeshDesc::default()
        .debug_name("colored_triangle")
        .vertices(vertices)
        .usage(MeshUsage::Static)
        .primitive_topology(PrimitiveTopology::TriangleList)
}

fn create_textured_quad() -> MeshDesc<TexturedVertex> {
    let vertices = vec![
        // Bottom-left
        TexturedVertex {
            position: [-0.5, -0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
        },
        // Bottom-right
        TexturedVertex {
            position: [0.5, -0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
        },
        // Top-right
        TexturedVertex {
            position: [0.5, 0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
        },
        // Top-left
        TexturedVertex {
            position: [-0.5, 0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
        },
    ];
    
    let indices = vec![
        0, 1, 2,  // First triangle
        2, 3, 0,  // Second triangle
    ];
    
    MeshDesc::default()
        .debug_name("textured_quad")
        .vertices(vertices)
        .indices(Some(monarch_mesh::MeshIndices::U16(
            indices.into_iter().map(|i| i as u16).collect()
        )))
        .usage(MeshUsage::Static)
        .primitive_topology(PrimitiveTopology::TriangleList)
}