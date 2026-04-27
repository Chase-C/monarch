extern crate proc_macro;

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

mod codegen;
mod parser;
mod types;

/// Derive macro for declaring GPU dispatcher topology.
///
/// # Struct form (single topology)
/// ```ignore
/// #[derive(GpuState)]
/// struct MyGpu<A: gpu::Api> {
///     #[dispatcher(Graphics | Compute | Transfer | Present)]
///     pub main: A::Dispatcher,
/// }
/// ```
///
/// # Enum form (fallback variants)
/// ```ignore
/// #[derive(GpuState)]
/// enum MyGpu<A: gpu::Api> {
///     #[gpu(priority = 1, requires(mesh_shaders))]
///     DedicatedTransfer {
///         #[dispatcher(Graphics | Compute | Present, priority = High)]
///         graphics: A::Dispatcher,
///         #[dispatcher(Transfer, priority = Low)]
///         transfer: A::Dispatcher,
///     },
///     #[gpu(priority = 2)]
///     SingleQueue {
///         #[dispatcher(Graphics | Compute | Transfer | Present)]
///         main: A::Dispatcher,
///     },
/// }
/// ```
#[proc_macro_derive(GpuState, attributes(dispatcher, gpu))]
pub fn derive_gpu_state(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let gpu_state = match types::GpuStateInput::parse(&input) {
        Ok(data) => data,
        Err(err) => return err.to_compile_error().into(),
    };
    let expanded = codegen::generate_gpu_state_impl(&gpu_state);
    TokenStream::from(expanded)
}
