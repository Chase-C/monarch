/// Identifies an input context (e.g., "gameplay", "menu", "dialogue").
///
/// Context identifiers are compile-time `&'static str` values. Define them
/// as constants to catch typos at compile time:
///
/// ```
/// use monarch_input::ContextId;
///
/// const GAMEPLAY: ContextId = ContextId::new("gameplay");
/// const MENU: ContextId = ContextId::new("menu");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContextId(pub(crate) &'static str);

impl ContextId {
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }
}
