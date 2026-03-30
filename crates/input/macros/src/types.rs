use proc_macro2::Ident;
use syn::Visibility;

/// Parsed representation of a single action variant.
pub struct ActionVariant {
    /// Original variant name (e.g., `Jump`, `Move`).
    pub ident: Ident,
    /// Signal type: "bool", "f32", or "f32x2".
    pub signal_kind: SignalType,
    /// Optional rename for generated accessor/event names.
    pub rename: Option<String>,
    /// 0-based index in declaration order.
    pub index: usize,
}

/// The signal type associated with an action variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalType {
    Bool,
    F32,
    F32x2,
}

/// Fully parsed input to the derive macro.
pub struct InputActionsData {
    /// The name of the user's action enum.
    pub enum_ident: Ident,
    /// Visibility of the source enum.
    pub vis: Visibility,
    /// Parsed variants.
    pub variants: Vec<ActionVariant>,
}

impl ActionVariant {
    /// The name used for generated accessors and event variants.
    /// Uses `rename` if present, otherwise snake_case of the variant ident.
    pub fn accessor_name(&self) -> String {
        if let Some(ref rename) = self.rename {
            rename.clone()
        } else {
            to_snake_case(&self.ident.to_string())
        }
    }

    /// The name used for the event enum variant.
    /// Uses the rename value (PascalCase) if present, otherwise the original ident.
    pub fn event_variant_name(&self) -> String {
        if let Some(ref rename) = self.rename {
            to_pascal_case(rename)
        } else {
            self.ident.to_string()
        }
    }

}

fn to_snake_case(s: &str) -> String {
    let mut result = String::with_capacity(s.len() + 4);
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                result.push('_');
            }
            result.push(ch.to_lowercase().next().unwrap());
        } else {
            result.push(ch);
        }
    }
    result
}

fn to_pascal_case(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut capitalize_next = true;
    for ch in s.chars() {
        if ch == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            result.push(ch.to_uppercase().next().unwrap());
            capitalize_next = false;
        } else {
            result.push(ch);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_case_conversion() {
        assert_eq!(to_snake_case("Jump"), "jump");
        assert_eq!(to_snake_case("HeavyAttack"), "heavy_attack");
        // "Move" → "move" (raw string; callers use rename to avoid keyword collisions)
        assert_eq!(to_snake_case("Move"), "move");
    }

    #[test]
    fn pascal_case_conversion() {
        assert_eq!(to_pascal_case("movement"), "Movement");
        assert_eq!(to_pascal_case("heavy_attack"), "HeavyAttack");
    }
}
