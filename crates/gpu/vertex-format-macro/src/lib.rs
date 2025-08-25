use proc_macro::TokenStream;
use syn::{parse_macro_input, DeriveInput};

mod parser;
mod codegen;
mod types;

use parser::VertexFormatData;

/// Derives the VertexFormat trait for a struct with #[vertex] attributes.
///
/// # Example
/// ```
/// use monarch_vertex_format_macro::VertexFormat;
/// 
/// #[derive(VertexFormat, Copy, Clone)]
/// struct Vertex {
///     #[vertex(location = 0)]
///     position: [f32; 3],
///     #[vertex(location = 1)]
///     normal: [f32; 3],
///     #[vertex(location = 2)]
///     uv: [f32; 2],
/// }
/// ```
#[proc_macro_derive(VertexFormat, attributes(vertex))]
pub fn derive_vertex_format(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    
    let vertex_data = match VertexFormatData::parse(&input) {
        Ok(data) => data,
        Err(err) => return err.to_compile_error().into(),
    };
    
    let expanded = codegen::generate_vertex_format_impl(&vertex_data);
    
    TokenStream::from(expanded)
}