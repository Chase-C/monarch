use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Data, DeriveInput, Fields};

/// Derive macro for generating ash-style chainable builder methods.
/// 
/// This macro generates setter methods that return `Self` by value, allowing
/// for method chaining without requiring a separate builder type or `.build()` call.
/// 
/// # Attributes
/// 
/// - `#[builder(into)]` on fields: Generated setter accepts `impl Into<FieldType>`
/// - `#[builder(skip)]` on fields: No setter generated for this field
/// - `#[builder(name = "custom_name")]` on fields: Use custom name for setter
/// 
/// # Example
/// 
/// ```rust
/// use monarch_builder_macro::ChainableBuilder;
/// 
/// #[derive(Default, ChainableBuilder)]
/// struct Config {
///     #[builder(into)]
///     name: String,
///     #[builder(skip)]
///     internal_id: u64,
///     timeout: u32,
/// }
/// 
/// let config = Config::default()
///     .name("test")  // accepts &str via Into<String>
///     .timeout(1000);
/// ```
#[proc_macro_derive(ChainableBuilder, attributes(builder))]
pub fn derive_chainable_builder(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    
    match generate_builder_impl(&input) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

fn generate_builder_impl(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let struct_name = &input.ident;
    let generics = &input.generics;
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => return Err(syn::Error::new_spanned(
                input,
                "ChainableBuilder only supports structs with named fields"
            )),
        },
        _ => return Err(syn::Error::new_spanned(
            input,
            "ChainableBuilder only supports structs"
        )),
    };
    
    let mut setter_methods = Vec::new();
    
    for field in fields {
        let field_name = field.ident.as_ref().unwrap();
        let field_type = &field.ty;
        
        // Parse field attributes
        let field_attrs = parse_field_attributes(&field.attrs)?;
        
        // Skip if marked with #[builder(skip)]
        if field_attrs.skip {
            continue;
        }
        
        let setter_name = field_attrs.name.unwrap_or_else(|| {
            // Remove leading underscore if present (for unused fields)
            let name_str = field_name.to_string();
            if let Some(stripped) = name_str.strip_prefix('_') {
                syn::Ident::new(stripped, field_name.span())
            } else {
                field_name.clone()
            }
        });
        
        let (param_type, assignment) = if field_attrs.into {
            // Check if field type is Option<T> and handle specially
            if is_option_type(field_type) {
                let inner_type = extract_option_inner_type(field_type);
                (
                    quote! { impl Into<#inner_type> }, 
                    quote! { Some(#field_name.into()) }
                )
            } else {
                // Generate `impl Into<FieldType>` parameter
                (quote! { impl Into<#field_type> }, quote! { #field_name.into() })
            }
        } else {
            // Use field type directly
            (quote! { #field_type }, quote! { #field_name })
        };
        
        let setter_method = quote! {
            #[doc = concat!("Set the `", stringify!(#field_name), "` field.")]
            pub fn #setter_name(mut self, #field_name: #param_type) -> Self {
                self.#field_name = #assignment;
                self
            }
        };
        
        setter_methods.push(setter_method);
    }
    
    let expanded = quote! {
        impl #impl_generics #struct_name #ty_generics #where_clause {
            #(#setter_methods)*
        }
    };
    
    Ok(expanded)
}

#[derive(Default)]
struct FieldAttributes {
    into: bool,
    skip: bool,
    name: Option<syn::Ident>,
}

fn parse_field_attributes(attrs: &[syn::Attribute]) -> syn::Result<FieldAttributes> {
    let mut field_attrs = FieldAttributes::default();
    
    for attr in attrs {
        if !attr.path().is_ident("builder") {
            continue;
        }
        
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("into") {
                field_attrs.into = true;
                Ok(())
            } else if meta.path.is_ident("skip") {
                field_attrs.skip = true;
                Ok(())
            } else if meta.path.is_ident("name") {
                let value = meta.value()?;
                let name_str: syn::LitStr = value.parse()?;
                field_attrs.name = Some(syn::Ident::new(&name_str.value(), name_str.span()));
                Ok(())
            } else {
                Err(meta.error("Unknown builder attribute"))
            }
        })?;
    }
    
    Ok(field_attrs)
}

/// Check if a type is Option<T>
fn is_option_type(ty: &syn::Type) -> bool {
    if let syn::Type::Path(type_path) = ty {
        if let Some(segment) = type_path.path.segments.last() {
            return segment.ident == "Option";
        }
    }
    false
}

/// Extract the inner type T from Option<T>
fn extract_option_inner_type(ty: &syn::Type) -> &syn::Type {
    if let syn::Type::Path(type_path) = ty {
        if let Some(segment) = type_path.path.segments.last() {
            if segment.ident == "Option" {
                if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                    if let Some(syn::GenericArgument::Type(inner_ty)) = args.args.first() {
                        return inner_ty;
                    }
                }
            }
        }
    }
    // Fallback - this shouldn't happen if is_option_type returned true
    ty
}