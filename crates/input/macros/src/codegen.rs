use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote};

use crate::types::{InputActionsData, SignalType};

pub fn generate(data: &InputActionsData) -> TokenStream {
    let storage = generate_storage(data);
    let storage_ops = generate_storage_ops(data);
    let input_actions_impl = generate_input_actions_impl(data);
    let event_enum = generate_event_enum(data);
    let accessor_trait = generate_accessor_trait(data);

    quote! {
        #storage
        #storage_ops
        #input_actions_impl
        #event_enum
        #accessor_trait
    }
}

fn generate_storage(data: &InputActionsData) -> TokenStream {
    let vis = &data.vis;
    let storage_ident = format_ident!("{}Storage", data.enum_ident);

    let fields: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let name = Ident::new(&v.accessor_name(), Span::call_site());
            match v.signal_kind {
                SignalType::Bool => quote! { #name: bool },
                SignalType::F32 => quote! { #name: f32 },
                SignalType::F32x2 => quote! { #name: [f32; 2] },
            }
        })
        .collect();

    let default_fields: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let name = Ident::new(&v.accessor_name(), Span::call_site());
            match v.signal_kind {
                SignalType::Bool => quote! { #name: false },
                SignalType::F32 => quote! { #name: 0.0 },
                SignalType::F32x2 => quote! { #name: [0.0, 0.0] },
            }
        })
        .collect();

    quote! {
        #[doc(hidden)]
        #vis struct #storage_ident {
            #(pub(crate) #fields,)*
        }

        impl Default for #storage_ident {
            fn default() -> Self {
                Self {
                    #(#default_fields,)*
                }
            }
        }
    }
}

fn generate_storage_ops(data: &InputActionsData) -> TokenStream {
    let enum_ident = &data.enum_ident;
    let storage_ident = format_ident!("{}Storage", data.enum_ident);

    let signal_kind_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let idx = v.index;
            let kind = match v.signal_kind {
                SignalType::Bool => quote! { monarch_input::SignalKind::Bool },
                SignalType::F32 => quote! { monarch_input::SignalKind::F32 },
                SignalType::F32x2 => quote! { monarch_input::SignalKind::F32x2 },
            };
            quote! { #idx => #kind }
        })
        .collect();

    let get_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let idx = v.index;
            let name = Ident::new(&v.accessor_name(), Span::call_site());
            match v.signal_kind {
                SignalType::Bool => quote! { #idx => monarch_input::RawSignal::Bool(self.#name) },
                SignalType::F32 => quote! { #idx => monarch_input::RawSignal::F32(self.#name) },
                SignalType::F32x2 => {
                    quote! { #idx => monarch_input::RawSignal::F32x2(self.#name) }
                }
            }
        })
        .collect();

    let set_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let idx = v.index;
            let name = Ident::new(&v.accessor_name(), Span::call_site());
            match v.signal_kind {
                SignalType::Bool => {
                    quote! { (#idx, monarch_input::RawSignal::Bool(v)) => self.#name = v }
                }
                SignalType::F32 => {
                    quote! { (#idx, monarch_input::RawSignal::F32(v)) => self.#name = v }
                }
                SignalType::F32x2 => {
                    quote! { (#idx, monarch_input::RawSignal::F32x2(v)) => self.#name = v }
                }
            }
        })
        .collect();

    let count = data.variants.len();

    quote! {
        impl monarch_input::StorageOps<#enum_ident> for #storage_ident {
            fn signal_kind(action_index: usize) -> monarch_input::SignalKind {
                match action_index {
                    #(#signal_kind_arms,)*
                    _ => unreachable!("invalid action index"),
                }
            }

            fn get(&self, action_index: usize) -> monarch_input::RawSignal {
                match action_index {
                    #(#get_arms,)*
                    _ => unreachable!("invalid action index"),
                }
            }

            fn set(&mut self, action_index: usize, value: monarch_input::RawSignal) {
                match (action_index, value) {
                    #(#set_arms,)*
                    _ => unreachable!("invalid action index or signal type mismatch"),
                }
            }

            fn action_count() -> usize {
                #count
            }
        }
    }
}

fn generate_input_actions_impl(data: &InputActionsData) -> TokenStream {
    let enum_ident = &data.enum_ident;
    let storage_ident = format_ident!("{}Storage", data.enum_ident);
    let event_ident = format_ident!("{}Event", data.enum_ident);
    let count = data.variants.len();

    let index_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let variant = &v.ident;
            let idx = v.index;
            quote! { #enum_ident::#variant => #idx }
        })
        .collect();

    let signal_kind_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let variant = &v.ident;
            let kind = match v.signal_kind {
                SignalType::Bool => quote! { monarch_input::SignalKind::Bool },
                SignalType::F32 => quote! { monarch_input::SignalKind::F32 },
                SignalType::F32x2 => quote! { monarch_input::SignalKind::F32x2 },
            };
            quote! { #enum_ident::#variant => #kind }
        })
        .collect();

    let from_index_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let variant = &v.ident;
            let idx = v.index;
            quote! { #idx => #enum_ident::#variant }
        })
        .collect();

    let make_event_arms: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let idx = v.index;
            let event_variant = Ident::new(&v.event_variant_name(), Span::call_site());
            match v.signal_kind {
                SignalType::Bool => quote! {
                    #idx => {
                        let monarch_input::RawSignal::Bool(value) = value else { unreachable!() };
                        let monarch_input::RawSignal::Bool(prev) = prev else { unreachable!() };
                        #event_ident::#event_variant { value, prev, timestamp, phase }
                    }
                },
                SignalType::F32 => quote! {
                    #idx => {
                        let monarch_input::RawSignal::F32(value) = value else { unreachable!() };
                        let monarch_input::RawSignal::F32(prev) = prev else { unreachable!() };
                        #event_ident::#event_variant { value, prev, timestamp, phase }
                    }
                },
                SignalType::F32x2 => quote! {
                    #idx => {
                        let monarch_input::RawSignal::F32x2(value) = value else { unreachable!() };
                        let monarch_input::RawSignal::F32x2(prev) = prev else { unreachable!() };
                        #event_ident::#event_variant { value, prev, timestamp, phase }
                    }
                },
            }
        })
        .collect();

    quote! {
        impl monarch_input::action::InputActions for #enum_ident {
            type Storage = #storage_ident;
            type Event = #event_ident;

            fn index(&self) -> usize {
                match self {
                    #(#index_arms,)*
                }
            }

            fn signal_kind(&self) -> monarch_input::SignalKind {
                match self {
                    #(#signal_kind_arms,)*
                }
            }

            fn count() -> usize {
                #count
            }

            fn from_index(index: usize) -> Self {
                match index {
                    #(#from_index_arms,)*
                    _ => unreachable!("invalid action index"),
                }
            }

            fn make_event(
                index: usize,
                value: monarch_input::RawSignal,
                prev: monarch_input::RawSignal,
                timestamp: std::time::Duration,
                phase: monarch_input::Phase,
            ) -> Self::Event {
                match index {
                    #(#make_event_arms)*
                    _ => unreachable!("invalid action index"),
                }
            }
        }
    }
}

fn generate_event_enum(data: &InputActionsData) -> TokenStream {
    let vis = &data.vis;
    let event_ident = format_ident!("{}Event", data.enum_ident);

    let variants: Vec<TokenStream> = data
        .variants
        .iter()
        .map(|v| {
            let event_variant = Ident::new(&v.event_variant_name(), Span::call_site());
            match v.signal_kind {
                SignalType::Bool => quote! {
                    #event_variant {
                        value: bool,
                        prev: bool,
                        timestamp: std::time::Duration,
                        phase: monarch_input::Phase,
                    }
                },
                SignalType::F32 => quote! {
                    #event_variant {
                        value: f32,
                        prev: f32,
                        timestamp: std::time::Duration,
                        phase: monarch_input::Phase,
                    }
                },
                SignalType::F32x2 => quote! {
                    #event_variant {
                        value: [f32; 2],
                        prev: [f32; 2],
                        timestamp: std::time::Duration,
                        phase: monarch_input::Phase,
                    }
                },
            }
        })
        .collect();

    quote! {
        #[derive(Debug, Clone)]
        #vis enum #event_ident {
            #(#variants,)*
        }
    }
}

fn generate_accessor_trait(data: &InputActionsData) -> TokenStream {
    let vis = &data.vis;
    let enum_ident = &data.enum_ident;
    let trait_ident = format_ident!("{}Accessors", data.enum_ident);

    let trait_methods: Vec<TokenStream> = data
        .variants
        .iter()
        .flat_map(|v| {
            let name = Ident::new(&v.accessor_name(), Span::call_site());
            let mut methods = vec![];

            match v.signal_kind {
                SignalType::Bool => {
                    methods.push(quote! { fn #name(&self) -> bool; });
                }
                SignalType::F32 => {
                    methods.push(quote! { fn #name(&self) -> f32; });
                }
                SignalType::F32x2 => {
                    let name_x = format_ident!("{}_x", v.accessor_name());
                    let name_y = format_ident!("{}_y", v.accessor_name());
                    methods.push(quote! { fn #name(&self) -> [f32; 2]; });
                    methods.push(quote! { fn #name_x(&self) -> f32; });
                    methods.push(quote! { fn #name_y(&self) -> f32; });
                }
            }

            methods
        })
        .collect();

    let impl_methods: Vec<TokenStream> = data
        .variants
        .iter()
        .flat_map(|v| {
            let name = Ident::new(&v.accessor_name(), Span::call_site());
            let mut methods = vec![];

            match v.signal_kind {
                SignalType::Bool => {
                    methods.push(quote! {
                        fn #name(&self) -> bool {
                            self.storage().#name
                        }
                    });
                }
                SignalType::F32 => {
                    methods.push(quote! {
                        fn #name(&self) -> f32 {
                            self.storage().#name
                        }
                    });
                }
                SignalType::F32x2 => {
                    let name_x = format_ident!("{}_x", v.accessor_name());
                    let name_y = format_ident!("{}_y", v.accessor_name());
                    methods.push(quote! {
                        fn #name(&self) -> [f32; 2] {
                            self.storage().#name
                        }
                    });
                    methods.push(quote! {
                        fn #name_x(&self) -> f32 {
                            self.storage().#name[0]
                        }
                    });
                    methods.push(quote! {
                        fn #name_y(&self) -> f32 {
                            self.storage().#name[1]
                        }
                    });
                }
            }

            methods
        })
        .collect();

    quote! {
        #vis trait #trait_ident {
            #(#trait_methods)*

            /// Returns the hold progress for an action with a `.hold()` binding.
            /// Ramps from `0.0` to `1.0` over the hold duration. Returns `0.0`
            /// if not held or if the action has no `.hold()` binding.
            fn hold_progress(&self, action: #enum_ident) -> f32;
        }

        impl #trait_ident for monarch_input::InputMap<#enum_ident> {
            #(#impl_methods)*

            fn hold_progress(&self, action: #enum_ident) -> f32 {
                self.hold_progress_for(action)
            }
        }
    }
}
