use proc_macro2::Span;
use syn::{Generics, Ident, Visibility};

/// Parsed representation of a `#[derive(GpuState)]` input.
pub struct GpuStateInput {
    pub name: Ident,
    pub generics: Generics,
    pub kind: GpuStateKind,
}

pub enum GpuStateKind {
    Struct(StructVariant),
    Enum(Vec<EnumVariant>),
}

pub struct StructVariant {
    pub dispatchers: Vec<DispatcherField>,
}

pub struct EnumVariant {
    pub name: Ident,
    pub priority: u32,
    pub priority_span: Span,
    pub required_extensions: Vec<String>,
    pub dispatchers: Vec<DispatcherField>,
}

pub struct DispatcherField {
    pub name: Ident,
    #[allow(dead_code)]
    pub visibility: Visibility,
    pub capabilities: Vec<String>,
    pub priority: Option<String>,
}

/// Known capability names that can appear in `#[dispatcher(...)]`.
pub const VALID_CAPABILITIES: &[&str] = &["Graphics", "Compute", "Transfer", "Present"];

/// Known priority values for dispatchers.
pub const VALID_PRIORITIES: &[&str] = &["High", "Medium", "Low"];

/// Known extension names for `requires(...)`.
pub const VALID_EXTENSIONS: &[&str] = &["mesh_shaders"];
