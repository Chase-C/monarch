use syn::{Data, DeriveInput, Error, Fields, LitInt, Result, Token};
use syn::parse::ParseStream;

use crate::types::*;

impl GpuStateInput {
    pub fn parse(input: &DeriveInput) -> Result<Self> {
        let name = input.ident.clone();
        let generics = input.generics.clone();

        let kind = match &input.data {
            Data::Struct(data) => {
                let fields = match &data.fields {
                    Fields::Named(f) => f,
                    _ => {
                        return Err(Error::new_spanned(
                            input,
                            "GpuState: only named-field structs are supported",
                        ))
                    }
                };
                let dispatchers = parse_dispatcher_fields(&fields.named)?;
                if dispatchers.is_empty() {
                    return Err(Error::new_spanned(
                        input,
                        "GpuState: struct must have at least one #[dispatcher(...)] field",
                    ));
                }
                GpuStateKind::Struct(StructVariant { dispatchers })
            }
            Data::Enum(data) => {
                let mut variants = Vec::new();
                for variant in &data.variants {
                    // Must be named fields
                    let fields = match &variant.fields {
                        Fields::Named(f) => f,
                        Fields::Unit => {
                            return Err(Error::new_spanned(
                                variant,
                                "GpuState: enum variants must have named fields, \
                                 not unit variants",
                            ))
                        }
                        Fields::Unnamed(_) => {
                            return Err(Error::new_spanned(
                                variant,
                                "GpuState: enum variants must have named fields, \
                                 not tuple variants",
                            ))
                        }
                    };

                    // Parse #[gpu(priority = N, requires(...))]
                    let (priority, priority_span, required_extensions) =
                        parse_gpu_attr(&variant.attrs, &variant.ident)?;

                    let dispatchers = parse_dispatcher_fields(&fields.named)?;
                    if dispatchers.is_empty() {
                        return Err(Error::new_spanned(
                            variant,
                            format!(
                                "GpuState: variant `{}` must have at least one \
                                 #[dispatcher(...)] field",
                                variant.ident
                            ),
                        ));
                    }

                    variants.push(EnumVariant {
                        name: variant.ident.clone(),
                        priority,
                        priority_span,
                        required_extensions,
                        dispatchers,
                    });
                }

                if variants.is_empty() {
                    return Err(Error::new_spanned(
                        input,
                        "GpuState: enum must have at least one variant",
                    ));
                }

                // Check for duplicate priorities
                for i in 0..variants.len() {
                    for j in (i + 1)..variants.len() {
                        if variants[i].priority == variants[j].priority {
                            return Err(Error::new(
                                variants[j].priority_span,
                                format!(
                                    "GpuState: duplicate priority {} — \
                                     variant `{}` and `{}` have the same priority",
                                    variants[j].priority,
                                    variants[i].name,
                                    variants[j].name,
                                ),
                            ));
                        }
                    }
                }

                // Sort by priority ascending (lower number = higher priority)
                variants.sort_by_key(|v| v.priority);

                GpuStateKind::Enum(variants)
            }
            Data::Union(_) => {
                return Err(Error::new_spanned(
                    input,
                    "GpuState: unions are not supported",
                ))
            }
        };

        Ok(GpuStateInput {
            name,
            generics,
            kind,
        })
    }
}

/// Parse `#[gpu(priority = N, requires(...))]` on an enum variant.
fn parse_gpu_attr(
    attrs: &[syn::Attribute],
    variant_name: &syn::Ident,
) -> Result<(u32, proc_macro2::Span, Vec<String>)> {
    let mut priority: Option<(u32, proc_macro2::Span)> = None;
    let mut required_extensions: Vec<String> = Vec::new();

    let gpu_attr = attrs.iter().find(|a| a.path().is_ident("gpu"));
    let gpu_attr = match gpu_attr {
        Some(a) => a,
        None => {
            return Err(Error::new_spanned(
                variant_name,
                format!(
                    "GpuState: variant `{}` is missing #[gpu(priority = N)] attribute",
                    variant_name
                ),
            ))
        }
    };

    gpu_attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("priority") {
            let value = meta.value()?;
            let lit: LitInt = value.parse()?;
            let n: u32 = lit.base10_parse()?;
            priority = Some((n, lit.span()));
            Ok(())
        } else if meta.path.is_ident("requires") {
            meta.parse_nested_meta(|inner| {
                let ext_name = inner
                    .path
                    .get_ident()
                    .map(|id| id.to_string())
                    .ok_or_else(|| inner.error("expected extension name"))?;
                if !VALID_EXTENSIONS.contains(&ext_name.as_str()) {
                    return Err(inner.error(format!(
                        "GpuState: unrecognized extension `{}`. \
                         Valid extensions: {}",
                        ext_name,
                        VALID_EXTENSIONS.join(", ")
                    )));
                }
                required_extensions.push(ext_name);
                Ok(())
            })?;
            Ok(())
        } else {
            Err(meta.error("GpuState: expected `priority` or `requires`"))
        }
    })?;

    let (prio, span) = priority.ok_or_else(|| {
        Error::new_spanned(
            gpu_attr,
            format!(
                "GpuState: variant `{}` must specify priority, \
                 e.g. #[gpu(priority = 1)]",
                variant_name
            ),
        )
    })?;

    Ok((prio, span, required_extensions))
}

/// Parse `#[dispatcher(...)]` fields from named fields.
fn parse_dispatcher_fields(
    fields: &syn::punctuated::Punctuated<syn::Field, syn::Token![,]>,
) -> Result<Vec<DispatcherField>> {
    let mut dispatchers = Vec::new();

    for field in fields {
        let Some(dispatcher_attr) = field.attrs.iter().find(|a| a.path().is_ident("dispatcher"))
        else {
            continue;
        };

        let field_name = field
            .ident
            .as_ref()
            .ok_or_else(|| Error::new_spanned(field, "Field must have a name"))?
            .clone();

        // Validate field type ends with "Dispatcher"
        validate_dispatcher_type(&field.ty, field)?;

        // Parse: #[dispatcher(Graphics | Compute | Present, priority = High)]
        // Custom parser because `|` is not supported by parse_nested_meta.
        let (capabilities, priority) =
            dispatcher_attr.parse_args_with(parse_dispatcher_args)?;

        if capabilities.is_empty() {
            return Err(Error::new_spanned(
                dispatcher_attr,
                "GpuState: #[dispatcher(...)] must specify at least one capability",
            ));
        }

        dispatchers.push(DispatcherField {
            name: field_name,
            visibility: field.vis.clone(),
            capabilities,
            priority,
        });
    }

    Ok(dispatchers)
}

/// Parse `Graphics | Compute | Present, priority = High` inside #[dispatcher(...)].
///
/// Grammar: `Cap (| Cap)* (, priority = Ident)?`
fn parse_dispatcher_args(input: ParseStream) -> Result<(Vec<String>, Option<String>)> {
    let mut capabilities = Vec::new();
    let mut priority = None;

    // Parse first capability
    let ident: syn::Ident = input.parse()?;
    let ident_str = ident.to_string();
    if !VALID_CAPABILITIES.contains(&ident_str.as_str()) {
        return Err(Error::new_spanned(
            &ident,
            format!(
                "GpuState: unrecognized capability `{}`. Valid capabilities: {}",
                ident_str,
                VALID_CAPABILITIES.join(", ")
            ),
        ));
    }
    capabilities.push(ident_str);

    // Parse remaining `| Capability` tokens
    while input.peek(Token![|]) {
        input.parse::<Token![|]>()?;
        let ident: syn::Ident = input.parse()?;
        let ident_str = ident.to_string();
        if !VALID_CAPABILITIES.contains(&ident_str.as_str()) {
            return Err(Error::new_spanned(
                &ident,
                format!(
                    "GpuState: unrecognized capability `{}`. Valid capabilities: {}",
                    ident_str,
                    VALID_CAPABILITIES.join(", ")
                ),
            ));
        }
        capabilities.push(ident_str);
    }

    // Optional: `, priority = High`
    if input.peek(Token![,]) {
        input.parse::<Token![,]>()?;
        if !input.is_empty() {
            let key: syn::Ident = input.parse()?;
            if key != "priority" {
                return Err(Error::new_spanned(
                    &key,
                    format!("GpuState: expected `priority`, found `{}`", key),
                ));
            }
            input.parse::<Token![=]>()?;
            let value: syn::Ident = input.parse()?;
            let prio_str = value.to_string();
            if !VALID_PRIORITIES.contains(&prio_str.as_str()) {
                return Err(Error::new_spanned(
                    &value,
                    format!(
                        "GpuState: invalid dispatcher priority `{}`. \
                         Valid priorities: {}",
                        prio_str,
                        VALID_PRIORITIES.join(", ")
                    ),
                ));
            }
            priority = Some(prio_str);
        }
    }

    Ok((capabilities, priority))
}

fn validate_dispatcher_type(ty: &syn::Type, field: &syn::Field) -> Result<()> {
    // Check that the type path ends with "Dispatcher".
    // This covers `A::Dispatcher` and fully-qualified paths.
    let type_str = quote::quote!(#ty).to_string();
    if !type_str.contains("Dispatcher") {
        return Err(Error::new_spanned(
            field,
            format!(
                "GpuState: dispatcher field must have type `A::Dispatcher`, \
                 found `{}`",
                type_str
            ),
        ));
    }
    Ok(())
}
