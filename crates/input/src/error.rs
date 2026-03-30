use crate::source::Source;

/// Describes an overlap where two different actions share the same trigger source
/// in a single context.
#[derive(Debug, Clone)]
pub struct BindingConflict<A> {
    pub action_a: A,
    pub action_b: A,
    pub source: Source,
}
