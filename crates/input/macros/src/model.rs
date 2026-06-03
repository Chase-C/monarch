pub(crate) struct InputActionsModel {
    pub(crate) enum_ident: syn::Ident,
    pub(crate) enum_vis: syn::Visibility,
    pub(crate) actions: Vec<Action>,
}

pub(crate) struct Action {
    pub(crate) ident: syn::Ident,
    pub(crate) method: syn::Ident,
    pub(crate) kind: ActionKind,
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) enum ActionKind {
    Discrete,
    Trigger,
    AxisLevel,
    AxisDelta,
    VectorLevel,
    VectorDelta,
}
