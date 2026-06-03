use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, Fields, Meta};

use crate::model::{Action, ActionKind, InputActionsModel};
use crate::names::{is_keyword, is_reserved_accessor_method, is_reserved_builder_method, to_snake};

pub(crate) fn parse_input(input: DeriveInput) -> Result<InputActionsModel, TokenStream> {
    let DeriveInput {
        ident: enum_ident,
        vis: enum_vis,
        data,
        ..
    } = input;
    let syn::Data::Enum(data) = data else {
        return Err(quote!(compile_error!("InputActions can only be derived for enums");));
    };

    let mut actions = Vec::new();
    let mut accessor_names = HashSet::new();
    for variant in data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(quote!(compile_error!("InputActions variants must be fieldless");));
        }

        let mut kind = None;
        for attr in &variant.attrs {
            if attr.path().is_ident("discrete") || attr.path().is_ident("trigger") {
                if !matches!(attr.meta, Meta::Path(_)) {
                    return Err(quote!(compile_error!("InputActions action attributes do not accept arguments");));
                }
                if kind.is_some() {
                    return Err(quote!(compile_error!(
                        "InputActions variants must have exactly one action attribute"
                    );));
                }
                kind = Some(if attr.path().is_ident("discrete") {
                    ActionKind::Discrete
                } else {
                    ActionKind::Trigger
                });
            } else {
                return Err(quote!(compile_error!("unsupported InputActions action attribute");));
            }
        }
        let Some(kind) = kind else {
            return Err(quote!(compile_error!(
                "InputActions variants must be annotated with #[discrete] or #[trigger]"
            );));
        };

        let ident = variant.ident;
        let method_name = to_snake(&ident.to_string());
        if is_keyword(&method_name) {
            return Err(quote!(compile_error!("InputActions generated method name is a Rust keyword");));
        }
        if is_reserved_builder_method(&method_name) {
            return Err(quote!(compile_error!(
                "InputActions generated builder method name conflicts with monarch-input API"
            );));
        }

        let mut generated_names = vec![method_name.clone()];
        if kind == ActionKind::Discrete {
            generated_names.push(format!("{method_name}_pressed"));
            generated_names.push(format!("{method_name}_released"));
        }
        for generated_name in generated_names {
            if is_reserved_accessor_method(&generated_name) {
                return Err(quote!(compile_error!(
                    "InputActions generated accessor method name conflicts with monarch-input API"
                );));
            }
            if !accessor_names.insert(generated_name) {
                return Err(quote!(compile_error!(
                    "InputActions generated accessor method names must be unique"
                );));
            }
        }

        actions.push(Action {
            ident,
            method: format_ident!("{}", method_name),
            kind,
        });
    }

    Ok(InputActionsModel {
        enum_ident,
        enum_vis,
        actions,
    })
}
