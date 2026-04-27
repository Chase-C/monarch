use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, Result, Type};

/// Maps Rust types to monarch-gpu ImageFormat variants
pub fn map_type_to_image_format(ty: &Type) -> Result<TokenStream> {
    match ty {
        Type::Array(array) => {
            match (&*array.elem, &array.len) {
                // f32 arrays
                (
                    Type::Path(path),
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Int(n), ..
                    }),
                ) if path.path.is_ident("f32") => match n.base10_parse::<usize>()? {
                    1 => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32Float }),
                    2 => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32G32Float }),
                    3 => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32G32B32Float }),
                    4 => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32G32B32A32Float }),
                    _ => Err(Error::new_spanned(
                        ty,
                        "Unsupported f32 array size. Supported: [f32; 1..4]",
                    )),
                },
                // u8 arrays (typically for colors)
                (
                    Type::Path(path),
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Int(n), ..
                    }),
                ) if path.path.is_ident("u8") => match n.base10_parse::<usize>()? {
                    4 => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R8G8B8A8Unorm }),
                    _ => Err(Error::new_spanned(ty, "Unsupported u8 array size. Supported: [u8; 4]")),
                },
                // AIDEV-TODO: Add support for integer formats once available in monarch-gpu
                // For now, only f32 and u8 arrays are supported
                _ => Err(Error::new_spanned(ty, "Unsupported array type for vertex attribute")),
            }
        },
        Type::Path(path) => {
            // Handle scalar types
            if path.path.is_ident("f32") {
                Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32Float })
            } else {
                // Check for common math types (Vec2, Vec3, Vec4, etc.)
                let last_segment = path.path.segments.last().unwrap();
                match last_segment.ident.to_string().as_str() {
                    "Vec2" => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32G32Float }),
                    "Vec3" => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32G32B32Float }),
                    "Vec4" => Ok(quote! { monarch_gpu::types::rendering::ImageFormat::R32G32B32A32Float }),
                    // AIDEV-TODO: Add integer vector support once formats are available
                    _ => Err(Error::new_spanned(
                        ty,
                        format!(
                            "Unsupported type '{}' for vertex attribute. Currently supported: \
                        [f32; 1..4], [u8; 4], f32, Vec2, Vec3, Vec4",
                            last_segment.ident
                        ),
                    )),
                }
            }
        },
        _ => Err(Error::new_spanned(ty, "Unsupported type for vertex attribute")),
    }
}

/// Gets the size in bytes for a Rust type
pub fn get_type_size(ty: &Type) -> Result<usize> {
    match ty {
        Type::Array(array) => match (&*array.elem, &array.len) {
            (
                Type::Path(path),
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Int(n), ..
                }),
            ) => {
                let count = n.base10_parse::<usize>()?;
                let element_size = if path.path.is_ident("f32") {
                    4
                } else if path.path.is_ident("u8") {
                    1
                } else {
                    return Err(Error::new_spanned(ty, "Cannot determine size of array element"));
                };
                Ok(count * element_size)
            },
            _ => Err(Error::new_spanned(ty, "Cannot determine array size")),
        },
        Type::Path(path) => {
            if path.path.is_ident("f32") {
                Ok(4)
            } else {
                // Handle common math types
                let last_segment = path.path.segments.last().unwrap();
                match last_segment.ident.to_string().as_str() {
                    "Vec2" => Ok(8),  // 2 * 4 bytes
                    "Vec3" => Ok(12), // 3 * 4 bytes
                    "Vec4" => Ok(16), // 4 * 4 bytes
                    _ => Err(Error::new_spanned(ty, "Cannot determine size of type")),
                }
            }
        },
        _ => Err(Error::new_spanned(ty, "Cannot determine size of type")),
    }
}
