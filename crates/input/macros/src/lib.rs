use std::collections::HashSet;

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{DeriveInput, Fields, Meta, parse_macro_input};

#[proc_macro_derive(InputActions, attributes(discrete, trigger))]
pub fn input_actions(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let DeriveInput {
        ident: enum_ident,
        vis: enum_vis,
        data,
        ..
    } = input;
    let syn::Data::Enum(data) = data else {
        return quote!(compile_error!("InputActions can only be derived for enums");).into();
    };

    let mut actions = Vec::new();
    let mut accessor_names = HashSet::new();
    for variant in data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return quote!(compile_error!("InputActions variants must be fieldless");).into();
        }

        let mut kind = None;
        for attr in &variant.attrs {
            if attr.path().is_ident("discrete") || attr.path().is_ident("trigger") {
                if !matches!(attr.meta, Meta::Path(_)) {
                    return quote!(compile_error!("InputActions action attributes do not accept arguments");).into();
                }
                if kind.is_some() {
                    return quote!(compile_error!("InputActions variants must have exactly one action attribute");)
                        .into();
                }
                kind = Some(if attr.path().is_ident("discrete") {
                    ActionKind::Discrete
                } else {
                    ActionKind::Trigger
                });
            } else {
                return quote!(compile_error!("unsupported InputActions action attribute");).into();
            }
        }
        let Some(kind) = kind else {
            return quote!(compile_error!("InputActions variants must be annotated with #[discrete] or #[trigger]");)
                .into();
        };

        let ident = variant.ident;
        let method_name = to_snake(&ident.to_string());
        if is_keyword(&method_name) {
            return quote!(compile_error!("InputActions generated method name is a Rust keyword");).into();
        }
        if is_reserved_builder_method(&method_name) {
            return quote!(compile_error!(
                "InputActions generated builder method name conflicts with monarch-input API"
            );)
            .into();
        }

        let mut generated_names = vec![method_name.clone()];
        if kind == ActionKind::Discrete {
            generated_names.push(format!("{method_name}_pressed"));
            generated_names.push(format!("{method_name}_released"));
        }
        for generated_name in generated_names {
            if is_reserved_accessor_method(&generated_name) {
                return quote!(compile_error!(
                    "InputActions generated accessor method name conflicts with monarch-input API"
                );)
                .into();
            }
            if !accessor_names.insert(generated_name) {
                return quote!(compile_error!("InputActions generated accessor method names must be unique");).into();
            }
        }

        actions.push(Action {
            ident,
            method: format_ident!("{}", method_name),
            kind,
        });
    }

    let storage_ident = format_ident!("{}InputStorage", enum_ident);
    let event_ident = format_ident!("{}Event", enum_ident);
    let accessors_ident = format_ident!("{}Accessors", enum_ident);
    let builder_ident = format_ident!("{}BuilderExt", enum_ident);

    let variants: Vec<_> = actions.iter().map(|action| &action.ident).collect();
    let kind_arms = actions.iter().map(|action| {
        let variant = &action.ident;
        let kind = match action.kind {
            ActionKind::Discrete => quote!(::monarch_input::ActionKind::Discrete),
            ActionKind::Trigger => quote!(::monarch_input::ActionKind::Trigger),
        };
        quote!(Self::#variant => #kind)
    });

    let discrete: Vec<_> = actions
        .iter()
        .filter(|action| action.kind == ActionKind::Discrete)
        .collect();
    let triggers: Vec<_> = actions
        .iter()
        .filter(|action| action.kind == ActionKind::Trigger)
        .collect();

    let discrete_methods: Vec<_> = discrete.iter().map(|action| &action.method).collect();
    let discrete_variants: Vec<_> = discrete.iter().map(|action| &action.ident).collect();
    let pressed_methods: Vec<_> = discrete
        .iter()
        .map(|action| format_ident!("{}_pressed", action.method))
        .collect();
    let released_methods: Vec<_> = discrete
        .iter()
        .map(|action| format_ident!("{}_released", action.method))
        .collect();
    let current_fields: Vec<_> = discrete
        .iter()
        .map(|action| format_ident!("{}", action.method))
        .collect();
    let pressed_fields: Vec<_> = discrete
        .iter()
        .map(|action| format_ident!("{}_pressed", action.method))
        .collect();
    let released_fields: Vec<_> = discrete
        .iter()
        .map(|action| format_ident!("{}_released", action.method))
        .collect();

    let trigger_methods: Vec<_> = triggers.iter().map(|action| &action.method).collect();
    let trigger_variants: Vec<_> = triggers.iter().map(|action| &action.ident).collect();
    let trigger_fields: Vec<_> = triggers
        .iter()
        .map(|action| format_ident!("{}", action.method))
        .collect();

    let storage_fields = quote! {
        #( #current_fields: bool, #pressed_fields: bool, #released_fields: bool, )*
        #( #trigger_fields: f32, )*
    };

    let event_variants = actions.iter().map(|action| {
        let variant = &action.ident;
        match action.kind {
            ActionKind::Discrete => {
                quote!(#variant { phase: ::monarch_input::Phase, timestamp: ::std::time::Duration })
            },
            ActionKind::Trigger => {
                quote!(#variant { phase: ::monarch_input::Phase, value: f32, timestamp: ::std::time::Duration })
            },
        }
    });

    let expanded = quote! {
        #[derive(Default)]
        #enum_vis struct #storage_ident { #storage_fields }

        #[derive(Debug, Clone, PartialEq)]
        #enum_vis enum #event_ident { #( #event_variants, )* }

        impl ::monarch_input::ActionStorage<#enum_ident> for #storage_ident {
            fn set_discrete(
                &mut self,
                action: #enum_ident,
                current: bool,
                pressed: bool,
                released: bool,
            ) {
                match action {
                    #( #enum_ident::#discrete_variants => {
                        self.#current_fields = current;
                        self.#pressed_fields = pressed;
                        self.#released_fields = released;
                    }, )*
                    _ => {}
                }
            }

            fn set_f32(
                &mut self,
                action: #enum_ident,
                value: f32,
            ) {
                match action {
                    #( #enum_ident::#trigger_variants => { self.#trigger_fields = value; }, )*
                    _ => {}
                }
            }
        }

        impl ::monarch_input::ActionEvent<#enum_ident> for #event_ident {
            fn discrete(action: #enum_ident, phase: ::monarch_input::Phase, timestamp: ::std::time::Duration) -> Self {
                match action {
                    #( #enum_ident::#discrete_variants => Self::#discrete_variants { phase, timestamp }, )*
                    _ => panic!("discrete event requested for non-discrete action"),
                }
            }

            fn f32(action: #enum_ident, phase: ::monarch_input::Phase, value: f32, timestamp: ::std::time::Duration) -> Self {
                match action {
                    #( #enum_ident::#trigger_variants => Self::#trigger_variants { phase, value, timestamp }, )*
                    _ => panic!("f32 event requested for non-f32 action"),
                }
            }
        }

        impl ::monarch_input::InputActions for #enum_ident {
            type Storage = #storage_ident;
            type Event = #event_ident;
            fn kind(self) -> ::monarch_input::ActionKind { match self { #( #kind_arms, )* } }
            fn variants() -> &'static [Self] { &[ #( Self::#variants, )* ] }
        }

        #enum_vis trait #accessors_ident {
            #( fn #discrete_methods(&self) -> bool; fn #pressed_methods(&self) -> bool; fn #released_methods(&self) -> bool; )*
            #( fn #trigger_methods(&self) -> f32; )*
        }
        impl #accessors_ident for ::monarch_input::InputMap<#enum_ident> {
            #( fn #discrete_methods(&self) -> bool { self.storage().#current_fields }
               fn #pressed_methods(&self) -> bool { self.storage().#pressed_fields }
               fn #released_methods(&self) -> bool { self.storage().#released_fields } )*
            #( fn #trigger_methods(&self) -> f32 { self.storage().#trigger_fields } )*
        }

        #enum_vis trait #builder_ident {
            #( fn #discrete_methods(&mut self) -> ::monarch_input::ButtonActionBuilder<'_, #enum_ident>; )*
            #( fn #trigger_methods(&mut self) -> ::monarch_input::TriggerActionBuilder<'_, #enum_ident>; )*
        }
        impl<'a> #builder_ident for ::monarch_input::MapBuilder<'a, #enum_ident> {
            #( fn #discrete_methods(&mut self) -> ::monarch_input::ButtonActionBuilder<'_, #enum_ident> { self.button(#enum_ident::#discrete_variants) } )*
            #( fn #trigger_methods(&mut self) -> ::monarch_input::TriggerActionBuilder<'_, #enum_ident> { self.trigger(#enum_ident::#trigger_variants) } )*
        }
    };
    expanded.into()
}

struct Action {
    ident: syn::Ident,
    method: syn::Ident,
    kind: ActionKind,
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum ActionKind {
    Discrete,
    Trigger,
}

fn to_snake(input: &str) -> String {
    let mut out = String::new();
    for (i, ch) in input.chars().enumerate() {
        if ch.is_uppercase() {
            if i != 0 {
                out.push('_');
            }
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_reserved_builder_method(value: &str) -> bool {
    matches!(value, "button" | "trigger")
}

fn is_reserved_accessor_method(value: &str) -> bool {
    matches!(
        value,
        "clear_pending" | "events" | "handle" | "storage" | "sync" | "tick"
    )
}

fn is_keyword(value: &str) -> bool {
    matches!(
        value,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
    )
}
