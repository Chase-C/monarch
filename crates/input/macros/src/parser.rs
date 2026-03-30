use syn::{Data, DeriveInput, Error, Fields, Result};

use crate::types::{ActionVariant, InputActionsData, SignalType};

impl InputActionsData {
    pub fn parse(input: &DeriveInput) -> Result<Self> {
        let data = match &input.data {
            Data::Enum(data) => data,
            _ => {
                return Err(Error::new_spanned(
                    input,
                    "InputActions can only be derived for enums",
                ))
            }
        };

        let mut variants = Vec::new();

        for (index, variant) in data.variants.iter().enumerate() {
            // Ensure unit variant (no fields)
            if !matches!(&variant.fields, Fields::Unit) {
                return Err(Error::new_spanned(
                    variant,
                    "InputActions variants must be unit variants (no fields)",
                ));
            }

            // Find #[signal(...)] attribute
            let signal_attr = variant
                .attrs
                .iter()
                .find(|attr| attr.path().is_ident("signal"));

            let signal_attr = match signal_attr {
                Some(attr) => attr,
                None => {
                    return Err(Error::new_spanned(
                        variant,
                        "each variant requires a #[signal(...)] attribute",
                    ))
                }
            };

            let (signal_kind, rename) = parse_signal_attr(signal_attr)?;

            variants.push(ActionVariant {
                ident: variant.ident.clone(),
                signal_kind,
                rename,
                index,
            });
        }

        if variants.is_empty() {
            return Err(Error::new_spanned(input, "enum must have at least one variant"));
        }

        Ok(InputActionsData {
            enum_ident: input.ident.clone(),
            vis: input.vis.clone(),
            variants,
        })
    }
}

/// Parse `#[signal(bool)]`, `#[signal(f32)]`, `#[signal([f32; 2])]`,
/// or with rename: `#[signal([f32; 2], rename = "movement")]`.
fn parse_signal_attr(attr: &syn::Attribute) -> Result<(SignalType, Option<String>)> {
    attr.parse_args_with(|input: syn::parse::ParseStream| {
        // Try to parse the signal type
        let signal_kind = if input.peek(syn::token::Bracket) {
            // Parse [f32; 2]
            let content;
            syn::bracketed!(content in input);
            let ty_ident: syn::Ident = content.parse()?;
            if ty_ident != "f32" {
                return Err(Error::new(ty_ident.span(), "expected f32 in array type"));
            }
            content.parse::<syn::Token![;]>()?;
            let lit: syn::LitInt = content.parse()?;
            let size: usize = lit.base10_parse()?;
            if size != 2 {
                return Err(Error::new(lit.span(), "only [f32; 2] is supported"));
            }
            SignalType::F32x2
        } else {
            // Parse bool or f32
            let ident: syn::Ident = input.parse()?;
            match ident.to_string().as_str() {
                "bool" => SignalType::Bool,
                "f32" => SignalType::F32,
                other => {
                    return Err(Error::new(
                        ident.span(),
                        format!("unsupported signal type `{other}`. Expected bool, f32, or [f32; 2]"),
                    ))
                }
            }
        };

        // Optional: , rename = "name"
        let rename = if input.peek(syn::Token![,]) {
            input.parse::<syn::Token![,]>()?;
            let key: syn::Ident = input.parse()?;
            if key != "rename" {
                return Err(Error::new(key.span(), "expected `rename`"));
            }
            input.parse::<syn::Token![=]>()?;
            let lit: syn::LitStr = input.parse()?;
            Some(lit.value())
        } else {
            None
        };

        Ok((signal_kind, rename))
    })
}
