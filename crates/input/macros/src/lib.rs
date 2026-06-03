use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod codegen;
mod model;
mod names;
mod parse;

#[proc_macro_derive(InputActions, attributes(discrete, trigger, axis, vector))]
pub fn input_actions(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match parse::parse_input(input) {
        Ok(model) => codegen::expand(model).into(),
        Err(error) => error.into(),
    }
}
