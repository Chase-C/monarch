use syn::{
    DeriveInput, Data, Fields, Field, Attribute, Lit, LitInt,
    Error, Result, Ident, Type,
};

#[derive(Clone)]
pub struct VertexAttribute {
    pub field_name: Ident,
    pub field_type: Type,
    pub location: u32,
    pub offset: usize,
    pub normalized: bool,
    pub instance_rate: bool,
}

pub struct VertexFormatData {
    pub struct_name: Ident,
    pub attributes: Vec<VertexAttribute>,
    pub total_size: usize,
}

impl VertexFormatData {
    pub fn parse(input: &DeriveInput) -> Result<Self> {
        let struct_name = input.ident.clone();
        
        let fields = match &input.data {
            Data::Struct(data_struct) => match &data_struct.fields {
                Fields::Named(fields) => &fields.named,
                Fields::Unnamed(_) => {
                    return Err(Error::new_spanned(input, "Tuple structs are not supported"));
                }
                Fields::Unit => {
                    return Err(Error::new_spanned(input, "Unit structs are not supported"));
                }
            },
            _ => {
                return Err(Error::new_spanned(input, "Only structs are supported"));
            }
        };

        let mut attributes = Vec::new();
        let mut current_offset = 0usize;

        for field in fields.iter() {
            if let Some(vertex_attr) = Self::parse_vertex_attribute(field, current_offset)? {
                current_offset = vertex_attr.offset + crate::types::get_type_size(&vertex_attr.field_type)?;
                attributes.push(vertex_attr);
            }
        }

        if attributes.is_empty() {
            return Err(Error::new_spanned(
                input,
                "At least one field must have a #[vertex] attribute"
            ));
        }

        // Validate locations are unique and sequential
        attributes.sort_by_key(|attr| attr.location);
        for (i, attr) in attributes.iter().enumerate() {
            if i > 0 && attr.location == attributes[i - 1].location {
                return Err(Error::new_spanned(
                    &attr.field_name,
                    format!("Duplicate vertex location {}", attr.location)
                ));
            }
        }

        Ok(VertexFormatData {
            struct_name,
            total_size: current_offset,
            attributes,
        })
    }

    fn parse_vertex_attribute(field: &Field, current_offset: usize) -> Result<Option<VertexAttribute>> {
        let field_name = field.ident.as_ref()
            .ok_or_else(|| Error::new_spanned(field, "Field must have a name"))?
            .clone();
        
        let field_type = field.ty.clone();

        // Look for #[vertex] attribute
        let mut vertex_attr: Option<&Attribute> = None;
        for attr in &field.attrs {
            if attr.path().is_ident("vertex") {
                vertex_attr = Some(attr);
                break;
            }
        }

        let vertex_attr = match vertex_attr {
            Some(attr) => attr,
            None => return Ok(None), // Field doesn't have #[vertex] attribute
        };

        // Parse attribute arguments
        let mut location: Option<u32> = None;
        let mut normalized = false;
        let mut instance_rate = false;

        vertex_attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("location") {
                let value = meta.value()?;
                match value.parse::<LitInt>()? {
                    lit => {
                        location = Some(lit.base10_parse()?);
                        Ok(())
                    }
                }
            } else if meta.path.is_ident("normalized") {
                if let Ok(value) = meta.value() {
                    match value.parse::<Lit>()? {
                        Lit::Bool(b) => normalized = b.value,
                        _ => return Err(meta.error("Expected boolean value for 'normalized'")),
                    }
                } else {
                    normalized = true; // #[vertex(normalized)] without value defaults to true
                }
                Ok(())
            } else if meta.path.is_ident("rate") {
                let value = meta.value()?;
                match value.parse::<Lit>()? {
                    Lit::Str(s) => {
                        match s.value().as_str() {
                            "vertex" => instance_rate = false,
                            "instance" => instance_rate = true,
                            _ => return Err(meta.error("Expected 'vertex' or 'instance' for rate")),
                        }
                        Ok(())
                    }
                    _ => Err(meta.error("Expected string value for 'rate'")),
                }
            } else {
                Err(meta.error("Unsupported vertex attribute parameter"))
            }
        })?;

        let location = location.ok_or_else(|| {
            Error::new_spanned(vertex_attr, "Missing required 'location' parameter")
        })?;

        Ok(Some(VertexAttribute {
            field_name,
            field_type,
            location,
            offset: current_offset,
            normalized,
            instance_rate,
        }))
    }
}