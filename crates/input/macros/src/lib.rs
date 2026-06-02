use std::collections::HashSet;

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{parse_macro_input, DeriveInput, Fields};

#[proc_macro_derive(InputActions, attributes(discrete))]
pub fn input_actions(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let DeriveInput { ident: enum_ident, vis: enum_vis, data, .. } = input;
    let syn::Data::Enum(data) = data else {
        return quote!(compile_error!("InputActions can only be derived for enums");).into();
    };

    let mut variants = Vec::new();
    let mut methods = Vec::new();
    let mut accessor_names = HashSet::new();
    for variant in data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return quote!(compile_error!("InputActions variants must be fieldless");).into();
        }
        let mut discrete = false;
        for attr in &variant.attrs {
            if attr.path().is_ident("discrete") {
                discrete = true;
            } else {
                return quote!(compile_error!("unsupported InputActions action attribute");).into();
            }
        }
        if !discrete {
            return quote!(compile_error!("InputActions variants must be annotated with #[discrete]");).into();
        }
        let ident = variant.ident;
        let method_name = to_snake(&ident.to_string());
        if is_keyword(&method_name) {
            return quote!(compile_error!("InputActions generated method name is a Rust keyword");).into();
        }
        for generated_name in [
            method_name.clone(),
            format!("{method_name}_pressed"),
            format!("{method_name}_released"),
        ] {
            if !accessor_names.insert(generated_name) {
                return quote!(compile_error!("InputActions generated accessor method names must be unique");).into();
            }
        }
        variants.push(ident.clone());
        methods.push(format_ident!("{}", method_name));
    }

    let storage_ident = format_ident!("{}InputStorage", enum_ident);
    let event_ident = format_ident!("{}Event", enum_ident);
    let accessors_ident = format_ident!("{}Accessors", enum_ident);
    let builder_ident = format_ident!("{}BuilderExt", enum_ident);
    let pressed_methods: Vec<_> = methods.iter().map(|m| format_ident!("{}_pressed", m)).collect();
    let released_methods: Vec<_> = methods.iter().map(|m| format_ident!("{}_released", m)).collect();
    let current_fields: Vec<_> = methods.iter().map(|m| format_ident!("{}", m)).collect();
    let pressed_fields: Vec<_> = methods.iter().map(|m| format_ident!("{}_pressed", m)).collect();
    let released_fields: Vec<_> = methods.iter().map(|m| format_ident!("{}_released", m)).collect();

    let expanded = quote! {
        #[derive(Default)]
        #enum_vis struct #storage_ident { #( #current_fields: bool, #pressed_fields: bool, #released_fields: bool, )* }

        #[derive(Debug, Clone, PartialEq)]
        #enum_vis enum #event_ident { #( #variants { phase: ::monarch_input::Phase, timestamp: ::std::time::Duration }, )* }

        impl ::monarch_input::ActionStorage<#enum_ident> for #storage_ident {
            fn set_discrete(
                &mut self,
                action: #enum_ident,
                current: bool,
                pressed: bool,
                released: bool,
            ) {
                match action { #( #enum_ident::#variants => { self.#current_fields = current; self.#pressed_fields = pressed; self.#released_fields = released; } )* }
            }
        }

        impl ::monarch_input::ActionEvent<#enum_ident> for #event_ident {
            fn discrete(action: #enum_ident, phase: ::monarch_input::Phase, timestamp: ::std::time::Duration) -> Self {
                match action { #( #enum_ident::#variants => Self::#variants { phase, timestamp }, )* }
            }
        }

        impl ::monarch_input::InputActions for #enum_ident {
            type Storage = #storage_ident;
            type Event = #event_ident;
            fn kind(self) -> ::monarch_input::ActionKind { match self { #( Self::#variants => ::monarch_input::ActionKind::Discrete, )* } }
            fn variants() -> &'static [Self] { &[ #( Self::#variants, )* ] }
        }

        #enum_vis trait #accessors_ident {
            #( fn #methods(&self) -> bool; fn #pressed_methods(&self) -> bool; fn #released_methods(&self) -> bool; )*
        }
        impl #accessors_ident for ::monarch_input::InputMap<#enum_ident> {
            #( fn #methods(&self) -> bool { self.storage().#current_fields }
               fn #pressed_methods(&self) -> bool { self.storage().#pressed_fields }
               fn #released_methods(&self) -> bool { self.storage().#released_fields } )*
        }

        #enum_vis trait #builder_ident {
            #( fn #methods(&mut self) -> ::monarch_input::ButtonActionBuilder<'_, #enum_ident>; )*
        }
        impl<'a> #builder_ident for ::monarch_input::MapBuilder<'a, #enum_ident> {
            #( fn #methods(&mut self) -> ::monarch_input::ButtonActionBuilder<'_, #enum_ident> { self.button(#enum_ident::#variants) } )*
        }
    };
    expanded.into()
}

fn to_snake(input: &str) -> String {
    let mut out = String::new();
    for (i, ch) in input.chars().enumerate() {
        if ch.is_uppercase() {
            if i != 0 { out.push('_'); }
            for lower in ch.to_lowercase() { out.push(lower); }
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_keyword(value: &str) -> bool {
    matches!(value, "as"|"break"|"const"|"continue"|"crate"|"else"|"enum"|"extern"|"false"|"fn"|"for"|"if"|"impl"|"in"|"let"|"loop"|"match"|"mod"|"move"|"mut"|"pub"|"ref"|"return"|"self"|"Self"|"static"|"struct"|"super"|"trait"|"true"|"type"|"unsafe"|"use"|"where"|"while"|"async"|"await"|"dyn")
}
