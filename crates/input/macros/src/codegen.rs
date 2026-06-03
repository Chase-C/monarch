use quote::{format_ident, quote};

use crate::model::{ActionKind, InputActionsModel};

pub(crate) fn expand(input: InputActionsModel) -> proc_macro2::TokenStream {
    let InputActionsModel {
        enum_ident,
        enum_vis,
        actions,
    } = input;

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
            ActionKind::AxisLevel => quote!(::monarch_input::ActionKind::AxisLevel),
            ActionKind::AxisDelta => quote!(::monarch_input::ActionKind::AxisDelta),
            ActionKind::VectorLevel => quote!(::monarch_input::ActionKind::VectorLevel),
            ActionKind::VectorDelta => quote!(::monarch_input::ActionKind::VectorDelta),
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
    let axes1d: Vec<_> = actions
        .iter()
        .filter(|action| action.kind == ActionKind::AxisLevel)
        .collect();
    let axes2d: Vec<_> = actions
        .iter()
        .filter(|action| action.kind == ActionKind::VectorLevel)
        .collect();
    let deltas1d: Vec<_> = actions
        .iter()
        .filter(|action| action.kind == ActionKind::AxisDelta)
        .collect();
    let deltas2d: Vec<_> = actions
        .iter()
        .filter(|action| action.kind == ActionKind::VectorDelta)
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

    let axis_methods: Vec<_> = axes1d.iter().map(|action| &action.method).collect();
    let axis_variants: Vec<_> = axes1d.iter().map(|action| &action.ident).collect();
    let axis_fields: Vec<_> = axes1d.iter().map(|action| format_ident!("{}", action.method)).collect();

    let delta_methods: Vec<_> = deltas1d.iter().map(|action| &action.method).collect();
    let delta_variants: Vec<_> = deltas1d.iter().map(|action| &action.ident).collect();
    let delta_fields: Vec<_> = deltas1d
        .iter()
        .map(|action| format_ident!("{}", action.method))
        .collect();

    let vector_actions: Vec<_> = axes2d.iter().chain(deltas2d.iter()).copied().collect();
    let vector_methods: Vec<_> = vector_actions.iter().map(|action| &action.method).collect();
    let vector_variants: Vec<_> = vector_actions.iter().map(|action| &action.ident).collect();
    let vector_fields: Vec<_> = vector_actions
        .iter()
        .map(|action| format_ident!("{}", action.method))
        .collect();
    let vector_x_methods: Vec<_> = vector_actions
        .iter()
        .map(|action| format_ident!("{}_x", action.method))
        .collect();
    let vector_y_methods: Vec<_> = vector_actions
        .iter()
        .map(|action| format_ident!("{}_y", action.method))
        .collect();
    let vector_magnitude_methods: Vec<_> = vector_actions
        .iter()
        .map(|action| format_ident!("{}_magnitude", action.method))
        .collect();
    let axis2d_methods: Vec<_> = axes2d.iter().map(|action| &action.method).collect();
    let axis2d_variants: Vec<_> = axes2d.iter().map(|action| &action.ident).collect();
    let delta2d_methods: Vec<_> = deltas2d.iter().map(|action| &action.method).collect();
    let delta2d_variants: Vec<_> = deltas2d.iter().map(|action| &action.ident).collect();

    let storage_fields = quote! {
        #( #current_fields: bool, #pressed_fields: bool, #released_fields: bool, )*
        #( #trigger_fields: f32, )*
        #( #axis_fields: f32, )*
        #( #delta_fields: f32, )*
        #( #vector_fields: [f32; 2], )*
    };

    let event_variants = actions.iter().map(|action| {
        let variant = &action.ident;
        match action.kind {
            ActionKind::Discrete => {
                quote!(#variant { phase: ::monarch_input::Phase, timestamp: ::std::time::Duration })
            },
            ActionKind::Trigger | ActionKind::AxisLevel | ActionKind::AxisDelta => {
                quote!(#variant { phase: ::monarch_input::Phase, value: f32, timestamp: ::std::time::Duration })
            },
            ActionKind::VectorLevel | ActionKind::VectorDelta => {
                quote!(#variant { phase: ::monarch_input::Phase, value: [f32; 2], timestamp: ::std::time::Duration })
            },
        }
    });

    quote! {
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
                    #( #enum_ident::#axis_variants => { self.#axis_fields = value; }, )*
                    #( #enum_ident::#delta_variants => { self.#delta_fields = value; }, )*
                    _ => {}
                }
            }

            fn set_vec2(
                &mut self,
                action: #enum_ident,
                value: [f32; 2],
            ) {
                match action {
                    #( #enum_ident::#vector_variants => { self.#vector_fields = value; }, )*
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
                    #( #enum_ident::#axis_variants => Self::#axis_variants { phase, value, timestamp }, )*
                    #( #enum_ident::#delta_variants => Self::#delta_variants { phase, value, timestamp }, )*
                    _ => panic!("f32 event requested for non-f32 action"),
                }
            }

            fn vec2(action: #enum_ident, phase: ::monarch_input::Phase, value: [f32; 2], timestamp: ::std::time::Duration) -> Self {
                match action {
                    #( #enum_ident::#vector_variants => Self::#vector_variants { phase, value, timestamp }, )*
                    _ => panic!("vec2 event requested for non-vec2 action"),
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
            #( fn #axis_methods(&self) -> f32; )*
            #( fn #delta_methods(&self) -> f32; )*
            #( fn #vector_methods(&self) -> [f32; 2]; fn #vector_x_methods(&self) -> f32; fn #vector_y_methods(&self) -> f32; fn #vector_magnitude_methods(&self) -> f32; )*
        }
        impl #accessors_ident for ::monarch_input::InputMap<#enum_ident> {
            #( fn #discrete_methods(&self) -> bool { self.storage().#current_fields }
               fn #pressed_methods(&self) -> bool { self.storage().#pressed_fields }
               fn #released_methods(&self) -> bool { self.storage().#released_fields } )*
            #( fn #trigger_methods(&self) -> f32 { self.storage().#trigger_fields } )*
            #( fn #axis_methods(&self) -> f32 { self.storage().#axis_fields } )*
            #( fn #delta_methods(&self) -> f32 { self.storage().#delta_fields } )*
            #( fn #vector_methods(&self) -> [f32; 2] { self.storage().#vector_fields }
               fn #vector_x_methods(&self) -> f32 { self.storage().#vector_fields[0] }
               fn #vector_y_methods(&self) -> f32 { self.storage().#vector_fields[1] }
               fn #vector_magnitude_methods(&self) -> f32 { self.storage().#vector_fields[0].hypot(self.storage().#vector_fields[1]) } )*
        }

        #enum_vis trait #builder_ident {
            #( fn #discrete_methods(&mut self) -> ::monarch_input::ButtonActionBuilder<'_, #enum_ident>; )*
            #( fn #trigger_methods(&mut self) -> ::monarch_input::TriggerActionBuilder<'_, #enum_ident>; )*
            #( fn #axis_methods(&mut self) -> ::monarch_input::Axis1DActionBuilder<'_, #enum_ident>; )*
            #( fn #delta_methods(&mut self) -> ::monarch_input::Delta1DActionBuilder<'_, #enum_ident>; )*
            #( fn #axis2d_methods(&mut self) -> ::monarch_input::Axis2DActionBuilder<'_, #enum_ident>; )*
            #( fn #delta2d_methods(&mut self) -> ::monarch_input::Delta2DActionBuilder<'_, #enum_ident>; )*
        }
        impl<'a> #builder_ident for ::monarch_input::MapBuilder<'a, #enum_ident> {
            #( fn #discrete_methods(&mut self) -> ::monarch_input::ButtonActionBuilder<'_, #enum_ident> { self.button(#enum_ident::#discrete_variants) } )*
            #( fn #trigger_methods(&mut self) -> ::monarch_input::TriggerActionBuilder<'_, #enum_ident> { self.trigger(#enum_ident::#trigger_variants) } )*
            #( fn #axis_methods(&mut self) -> ::monarch_input::Axis1DActionBuilder<'_, #enum_ident> { self.axis1d(#enum_ident::#axis_variants) } )*
            #( fn #delta_methods(&mut self) -> ::monarch_input::Delta1DActionBuilder<'_, #enum_ident> { self.delta1d(#enum_ident::#delta_variants) } )*
            #( fn #axis2d_methods(&mut self) -> ::monarch_input::Axis2DActionBuilder<'_, #enum_ident> { self.axis2d(#enum_ident::#axis2d_variants) } )*
            #( fn #delta2d_methods(&mut self) -> ::monarch_input::Delta2DActionBuilder<'_, #enum_ident> { self.delta2d(#enum_ident::#delta2d_variants) } )*
        }
    }
}
