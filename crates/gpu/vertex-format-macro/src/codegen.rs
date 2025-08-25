use proc_macro2::TokenStream;
use quote::quote;
use crate::parser::VertexFormatData;
use crate::types::map_type_to_image_format;

pub fn generate_vertex_format_impl(vertex_data: &VertexFormatData) -> TokenStream {
    let struct_name = &vertex_data.struct_name;
    let total_size = vertex_data.total_size;

    // Generate VertexAttribute constants
    let attributes = vertex_data.attributes.iter().map(|attr| {
        let location = attr.location;
        let offset = attr.offset as u32;
        let format = map_type_to_image_format(&attr.field_type)
            .unwrap_or_else(|err| err.to_compile_error());
        
        quote! {
            monarch_vertex_format_traits::VertexAttribute {
                location: #location,
                offset: #offset,
                format: #format,
            }
        }
    });

    // Generate BufferAttributes for the binding_desc method
    let buffer_attributes = vertex_data.attributes.iter().map(|attr| {
        let offset = attr.offset as u32;
        let format = map_type_to_image_format(&attr.field_type)
            .unwrap_or_else(|err| err.to_compile_error());
        
        quote! {
            monarch_gpu::types::shaders::BufferAttributes::default()
                .offset(#offset)
                .format(#format)
        }
    });

    quote! {
        // AIDEV-NOTE: Generated VertexFormat implementation for compile-time vertex layout validation

        impl monarch_vertex_format_traits::VertexFormat for #struct_name {
            const ATTRIBUTES: &'static [monarch_vertex_format_traits::VertexAttribute] = &[
                #(#attributes),*
            ];

            fn binding_desc() -> monarch_gpu::types::shaders::BufferBinding {
                monarch_gpu::types::shaders::BufferBinding::default()
                    .stride(#total_size as u32)
                    .attributes(vec![
                        #(#buffer_attributes),*
                    ])
                    .input_rate(monarch_gpu::types::rendering::InputRate::Vertex)
            }

            fn stride() -> u32 {
                #total_size as u32
            }
        }

        // AIDEV-NOTE: Implement unsafe Send/Sync for vertex data (required for GPU buffer uploads)
        unsafe impl Send for #struct_name {}
        unsafe impl Sync for #struct_name {}

        // AIDEV-NOTE: Default implementation for convenient zero-initialization during development
        impl Default for #struct_name {
            fn default() -> Self {
                unsafe { std::mem::zeroed() }
            }
        }
    }
}