use proc_macro::TokenStream;
use syn::{parse_macro_input, DeriveInput};

mod codegen;
mod parser;
mod types;

/// Derives the `InputActions` trait for an enum of game actions.
///
/// Each variant must have a `#[signal(type)]` attribute specifying its
/// signal type (`bool`, `f32`, or `[f32; 2]`). An optional `rename`
/// parameter overrides the generated accessor and event names.
///
/// # Example
///
/// ```ignore
/// use monarch_input::InputActions;
///
/// #[derive(InputActions, Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// pub enum Action {
///     #[signal(bool)]
///     Jump,
///
///     #[signal(f32)]
///     Throttle,
///
///     #[signal([f32; 2], rename = "movement")]
///     Move,
/// }
/// ```
///
/// This generates:
/// - `ActionStorage` — typed storage struct (one field per variant)
/// - `ActionEvent` — event enum with typed `value`/`prev`/`timestamp` fields
/// - `ActionAccessors` — trait with typed poll methods on `InputMap<Action>`
/// - `InputActions` impl — bridges the generic `InputMap` to typed storage
#[proc_macro_derive(InputActions, attributes(signal))]
pub fn derive_input_actions(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    let data = match types::InputActionsData::parse(&input) {
        Ok(data) => data,
        Err(err) => return err.to_compile_error().into(),
    };

    let expanded = codegen::generate(&data);
    TokenStream::from(expanded)
}
