use crate::id::AssetId;

pub trait Teardown: 'static {
    type Form: 'static;
    type Context;

    fn teardown(
        garbage: Vec<(AssetId, Self::Form)>,
        context: &mut Self::Context,
    );
}
