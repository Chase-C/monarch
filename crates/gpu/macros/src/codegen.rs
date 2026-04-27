use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::types::*;

pub fn generate_gpu_state_impl(input: &GpuStateInput) -> TokenStream {
    match &input.kind {
        GpuStateKind::Struct(s) => generate_struct_impl(input, s),
        GpuStateKind::Enum(variants) => generate_enum_impl(input, variants),
    }
}

fn generate_struct_impl(
    input: &GpuStateInput,
    s: &StructVariant,
) -> TokenStream {
    let name = &input.name;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    // Find the Api type parameter name (the one bounded by `gpu::Api` or `Api`)
    let api_param = find_api_type_param(&input.generics);

    let dispatcher_descs = generate_dispatcher_descs(&s.dispatchers);
    let dispatcher_count = s.dispatchers.len();
    let field_names: Vec<_> = s.dispatchers.iter().map(|d| &d.name).collect();

    // Capabilities for can_satisfy_dispatchers call
    let caps_for_check = generate_caps_list(&s.dispatchers);

    let struct_name_str = name.to_string();

    quote! {
        impl #impl_generics monarch_gpu::GpuState for #name #ty_generics #where_clause {
            type Api = #api_param;

            fn gpu_descs() -> Vec<monarch_gpu::DispatcherConfig> {
                vec![monarch_gpu::DispatcherConfig {
                    dispatchers: vec![#(#dispatcher_descs),*],
                }]
            }

            fn select_variant(
                queue_families: &[monarch_gpu::QueueFamilyInfo],
                _capabilities: &monarch_gpu::DeviceCapabilities,
            ) -> Result<usize, Vec<monarch_gpu::VariantRejection>> {
                if monarch_gpu::can_satisfy_dispatchers(
                    queue_families,
                    &[#(#caps_for_check),*],
                ) {
                    Ok(0)
                } else {
                    Err(vec![monarch_gpu::VariantRejection {
                        variant: #struct_name_str,
                        reason: monarch_gpu::RejectionReason::IncompatibleQueueFamilies,
                    }])
                }
            }

            fn from_dispatchers(
                variant: usize,
                dispatchers: Vec<<#api_param as monarch_gpu::Api>::Dispatcher>,
            ) -> Self {
                assert_eq!(variant, 0, "GpuState: struct has exactly one variant");
                assert_eq!(
                    dispatchers.len(),
                    #dispatcher_count,
                    "GpuState: expected {} dispatchers, got {}",
                    #dispatcher_count,
                    dispatchers.len(),
                );
                let mut dispatchers = dispatchers.into_iter();
                Self {
                    #(#field_names: dispatchers.next().unwrap(),)*
                }
            }
        }
    }
}

fn generate_enum_impl(
    input: &GpuStateInput,
    variants: &[EnumVariant],
) -> TokenStream {
    let name = &input.name;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let api_param = find_api_type_param(&input.generics);

    // gpu_descs: one DispatcherConfig per variant, in priority order
    let desc_entries: Vec<_> = variants
        .iter()
        .map(|v| {
            let descs = generate_dispatcher_descs(&v.dispatchers);
            quote! {
                monarch_gpu::DispatcherConfig {
                    dispatchers: vec![#(#descs),*],
                }
            }
        })
        .collect();

    // select_variant: check each variant in priority order
    let select_arms = generate_select_arms(variants);

    // from_dispatchers: match on variant index
    let from_arms: Vec<_> = variants
        .iter()
        .enumerate()
        .map(|(idx, v)| {
            let variant_name = &v.name;
            let variant_name_str = v.name.to_string();
            let count = v.dispatchers.len();
            let field_names: Vec<_> = v.dispatchers.iter().map(|d| &d.name).collect();
            quote! {
                #idx => {
                    debug_assert!(true, concat!("variant: ", #variant_name_str));
                    assert_eq!(
                        dispatchers.len(),
                        #count,
                        "GpuState: {} expects {} dispatchers, got {}",
                        #variant_name_str,
                        #count,
                        dispatchers.len(),
                    );
                    let mut dispatchers = dispatchers.into_iter();
                    Self::#variant_name {
                        #(#field_names: dispatchers.next().unwrap(),)*
                    }
                }
            }
        })
        .collect();

    let variant_count = variants.len();

    quote! {
        impl #impl_generics monarch_gpu::GpuState for #name #ty_generics #where_clause {
            type Api = #api_param;

            fn gpu_descs() -> Vec<monarch_gpu::DispatcherConfig> {
                vec![#(#desc_entries),*]
            }

            fn select_variant(
                queue_families: &[monarch_gpu::QueueFamilyInfo],
                capabilities: &monarch_gpu::DeviceCapabilities,
            ) -> Result<usize, Vec<monarch_gpu::VariantRejection>> {
                let mut rejections = Vec::new();
                #(#select_arms)*
                Err(rejections)
            }

            fn from_dispatchers(
                variant: usize,
                dispatchers: Vec<<#api_param as monarch_gpu::Api>::Dispatcher>,
            ) -> Self {
                match variant {
                    #(#from_arms)*
                    _ => panic!(
                        "GpuState: invalid variant index {}, {} has {} variants",
                        variant,
                        stringify!(#name),
                        #variant_count,
                    ),
                }
            }
        }
    }
}

fn generate_select_arms(variants: &[EnumVariant]) -> Vec<TokenStream> {
    variants
        .iter()
        .enumerate()
        .map(|(idx, v)| {
            let variant_name_str = v.name.to_string();
            let caps_for_check = generate_caps_list(&v.dispatchers);

            // Extension checks
            let ext_checks: Vec<_> = v
                .required_extensions
                .iter()
                .map(|ext| {
                    let field = format_ident!("{}", ext);
                    quote! {
                        if !capabilities.#field {
                            rejections.push(monarch_gpu::VariantRejection {
                                variant: #variant_name_str,
                                reason: monarch_gpu::RejectionReason::MissingExtension(#ext),
                            });
                        }
                    }
                })
                .collect();

            if ext_checks.is_empty() {
                // No extension requirements — just check queue families
                quote! {
                    if monarch_gpu::can_satisfy_dispatchers(
                        queue_families,
                        &[#(#caps_for_check),*],
                    ) {
                        return Ok(#idx);
                    } else {
                        rejections.push(monarch_gpu::VariantRejection {
                            variant: #variant_name_str,
                            reason: monarch_gpu::RejectionReason::IncompatibleQueueFamilies,
                        });
                    }
                }
            } else {
                // Check extensions first, then queue families
                // We need a block that either adds a rejection for extensions
                // or proceeds to check queue families
                let ext_field_checks: Vec<_> = v
                    .required_extensions
                    .iter()
                    .map(|ext| {
                        let field = format_ident!("{}", ext);
                        quote! { capabilities.#field }
                    })
                    .collect();

                // Find first missing extension
                let first_missing = v.required_extensions.iter().map(|ext| {
                    let field = format_ident!("{}", ext);
                    quote! {
                        if !capabilities.#field {
                            Some(#ext)
                        } else { None }
                    }
                });

                quote! {
                    {
                        let all_exts = #(#ext_field_checks)&&*;
                        if !all_exts {
                            // Find the first missing extension for the rejection reason
                            let missing = #(#first_missing.or)*(None);
                            rejections.push(monarch_gpu::VariantRejection {
                                variant: #variant_name_str,
                                reason: monarch_gpu::RejectionReason::MissingExtension(
                                    missing.unwrap_or("unknown"),
                                ),
                            });
                        } else if !monarch_gpu::can_satisfy_dispatchers(
                            queue_families,
                            &[#(#caps_for_check),*],
                        ) {
                            rejections.push(monarch_gpu::VariantRejection {
                                variant: #variant_name_str,
                                reason: monarch_gpu::RejectionReason::IncompatibleQueueFamilies,
                            });
                        } else {
                            return Ok(#idx);
                        }
                    }
                }
            }
        })
        .collect()
}

fn generate_dispatcher_descs(dispatchers: &[DispatcherField]) -> Vec<TokenStream> {
    dispatchers
        .iter()
        .map(|d| {
            let caps = generate_caps_expr(&d.capabilities);
            let priority = match d.priority.as_deref() {
                Some("High") => quote! { monarch_gpu::Priority::High },
                Some("Low") => quote! { monarch_gpu::Priority::Low },
                _ => quote! { monarch_gpu::Priority::Medium },
            };
            quote! {
                monarch_gpu::DispatcherDesc {
                    capabilities: #caps,
                    priority: #priority,
                }
            }
        })
        .collect()
}

fn generate_caps_list(dispatchers: &[DispatcherField]) -> Vec<TokenStream> {
    dispatchers
        .iter()
        .map(|d| generate_caps_expr(&d.capabilities))
        .collect()
}

fn generate_caps_expr(capabilities: &[String]) -> TokenStream {
    let parts: Vec<_> = capabilities
        .iter()
        .map(|c| {
            let ident = format_ident!("{}", c);
            quote! { monarch_gpu::DispatchCapabilities::#ident }
        })
        .collect();

    if parts.len() == 1 {
        parts[0].clone()
    } else {
        // Chain with `.union()`
        let first = &parts[0];
        let rest = &parts[1..];
        quote! { #first #(.union(#rest))* }
    }
}

fn find_api_type_param(generics: &syn::Generics) -> syn::Ident {
    // Look for a type parameter bounded by `Api` or `gpu::Api`
    for param in &generics.params {
        if let syn::GenericParam::Type(tp) = param {
            for bound in &tp.bounds {
                if let syn::TypeParamBound::Trait(tb) = bound {
                    let last_seg = tb.path.segments.last();
                    if let Some(seg) = last_seg {
                        if seg.ident == "Api" {
                            return tp.ident.clone();
                        }
                    }
                }
            }
        }
    }
    // Fallback: use 'A'
    format_ident!("A")
}
