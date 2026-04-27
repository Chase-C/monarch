use monarch_gpu::types::rendering::PrimitiveTopology;
use monarch_rendering::mesh::{MeshDesc, MeshIndices, MeshUsage, VertexFormat};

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

// Static vertex data - allows zero-copy MeshDesc creation
const TRIANGLE_VERTICES: [ColoredVertex; 3] = [
    ColoredVertex {
        position: [0.0, 0.5, 0.0],
        color: [1.0, 0.0, 0.0, 1.0], // Red
    },
    ColoredVertex {
        position: [-0.5, -0.5, 0.0],
        color: [0.0, 1.0, 0.0, 1.0], // Green
    },
    ColoredVertex {
        position: [0.5, -0.5, 0.0],
        color: [0.0, 0.0, 1.0, 1.0], // Blue
    },
];

const QUAD_VERTICES: [TexturedVertex; 4] = [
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

const QUAD_INDICES: [u16; 6] = [
    0, 1, 2, // First triangle
    2, 3, 0, // Second triangle
];

fn main() {
    println!("Monarch Mesh Examples");

    // Example 1: Simple triangle with colors (non-indexed)
    let triangle = MeshDesc {
        debug_name: Some("colored_triangle"),
        vertices: &TRIANGLE_VERTICES,
        usage: MeshUsage::Static,
        primitive_topology: PrimitiveTopology::TriangleList,
        ..Default::default()
    };

    println!("Created colored triangle with {} vertices", triangle.vertices.len());

    // Example 2: Textured quad (indexed)
    let quad = MeshDesc {
        debug_name: Some("textured_quad"),
        vertices: &QUAD_VERTICES,
        indices: Some(MeshIndices::U16(&QUAD_INDICES)),
        usage: MeshUsage::Static,
        primitive_topology: PrimitiveTopology::TriangleList,
        ..Default::default()
    };

    println!(
        "Created textured quad with {} vertices and {} indices",
        quad.vertices.len(),
        quad.indices.map(|i| i.len()).unwrap_or(0)
    );

    // Example 3: Dynamic vertex data (kept alive for MeshDesc lifetime)
    let dynamic_vertices = [
        ColoredVertex {
            position: [0.0, 1.0, 0.0],
            color: [1.0, 0.0, 0.0, 1.0],
        },
        ColoredVertex {
            position: [-1.0, -1.0, 0.0],
            color: [0.0, 1.0, 0.0, 1.0],
        },
        ColoredVertex {
            position: [1.0, -1.0, 0.0],
            color: [0.0, 0.0, 1.0, 1.0],
        },
    ];
    let builder_mesh = MeshDesc::<ColoredVertex> {
        vertices: &dynamic_vertices,
        ..Default::default()
    };

    println!(
        "Built mesh using MeshDesc with {} vertices",
        builder_mesh.vertices.len()
    );

    // Display vertex format information
    println!("\nColoredVertex format:");
    println!("  Stride: {} bytes", ColoredVertex::stride());
    println!("  Attributes: {}", ColoredVertex::ATTRIBUTES.len());
    for attr in ColoredVertex::ATTRIBUTES {
        println!(
            "    Location {}: offset {} bytes, format {:?}",
            attr.location, attr.offset, attr.format
        );
    }

    println!("\nTexturedVertex format:");
    println!("  Stride: {} bytes", TexturedVertex::stride());
    println!("  Attributes: {}", TexturedVertex::ATTRIBUTES.len());
    for attr in TexturedVertex::ATTRIBUTES {
        println!(
            "    Location {}: offset {} bytes, format {:?}",
            attr.location, attr.offset, attr.format
        );
    }
}
