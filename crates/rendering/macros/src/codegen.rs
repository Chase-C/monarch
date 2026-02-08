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
            monarch_rendering::mesh::VertexAttribute {
                location: #location,
                offset: #offset,
                format: #format,
            }
        }
    });

    quote! {
        impl monarch_rendering::mesh::VertexFormat for #struct_name {
            const ATTRIBUTES: &'static [monarch_rendering::mesh::VertexAttribute] = &[
                #(#attributes),*
            ];

            fn stride() -> u32 {
                #total_size as u32
            }
        }

        unsafe impl Send for #struct_name {}
        unsafe impl Sync for #struct_name {}

        impl Default for #struct_name {
            fn default() -> Self {
                unsafe { std::mem::zeroed() }
            }
        }
    }
}
