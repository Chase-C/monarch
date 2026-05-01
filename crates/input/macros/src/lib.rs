use proc_macro::TokenStream;

#[proc_macro_derive(InputActions)]
pub fn input_actions(_input: TokenStream) -> TokenStream {
    TokenStream::new()
}
