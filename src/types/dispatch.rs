use crate::{
    types,
    MonarchDispatcher,
    MonarchDispatcherInternal,
};

#[derive(Debug, Default)] pub struct Graphics;
#[derive(Debug, Default)] pub struct Compute;
#[derive(Debug, Default)] pub struct Transfer;
#[derive(Debug, Default)] pub struct Present;

pub trait ToCapabilities {
    fn to_capabilities() -> types::DispatchCapabilities;
}

impl ToCapabilities for Graphics {
    fn to_capabilities() -> types::DispatchCapabilities { types::DispatchCapabilities::Graphics }
}

impl ToCapabilities for Compute {
    fn to_capabilities() -> types::DispatchCapabilities { types::DispatchCapabilities::Compute }
}

impl ToCapabilities for Transfer {
    fn to_capabilities() -> types::DispatchCapabilities { types::DispatchCapabilities::Transfer }
}

impl ToCapabilities for Present {
    fn to_capabilities() -> types::DispatchCapabilities { types::DispatchCapabilities::Present }
}

impl ToCapabilities for () {
    fn to_capabilities() -> types::DispatchCapabilities { types::DispatchCapabilities::None }
}

impl<G, C, T, P> ToCapabilities for (G, C, T, P)
where
    G: ToCapabilities,
    C: ToCapabilities,
    T: ToCapabilities,
    P: ToCapabilities,
{
    fn to_capabilities() -> types::DispatchCapabilities {
        G::to_capabilities() | C::to_capabilities() | T::to_capabilities() | P::to_capabilities()
    }
}

pub trait TypeSelector {
    type First;
    type Second;
    type Third;
    type Fourth;
}

impl TypeSelector for Graphics {
    type First  = (Graphics,);
    type Second = ();
    type Third  = ();
    type Fourth = ();
}

impl TypeSelector for Compute {
    type First  = ();
    type Second = (Compute,);
    type Third  = ();
    type Fourth = ();
}

impl TypeSelector for Transfer {
    type First  = ();
    type Second = ();
    type Third  = (Transfer,);
    type Fourth = ();
}

impl TypeSelector for Present {
    type First  = ();
    type Second = ();
    type Third  = ();
    type Fourth = (Present,);
}

pub trait SelectType {
    type Output;
}

impl    SelectType for ((),)   { type Output = (); }
impl<T> SelectType for ((T,),) { type Output = T; }

impl    SelectType for ((),   ())   { type Output = (); }
impl<T> SelectType for ((T,), ())   { type Output = T; }
impl<T> SelectType for ((),   (T,)) { type Output = T; }

impl    SelectType for ((),   (),   ())   { type Output = (); }
impl<T> SelectType for ((T,), (),   ())   { type Output = T; }
impl<T> SelectType for ((),   (T,), ())   { type Output = T; }
impl<T> SelectType for ((),   (),   (T,)) { type Output = T; }

impl    SelectType for ((),   (),   (),   ())   { type Output = (); }
impl<T> SelectType for ((T,), (),   (),   ())   { type Output = T; }
impl<T> SelectType for ((),   (T,), (),   ())   { type Output = T; }
impl<T> SelectType for ((),   (),   (T,), ())   { type Output = T; }
impl<T> SelectType for ((),   (),   (),   (T,)) { type Output = T; }

pub trait Capabilities {
    type Output;
}

impl Capabilities for Graphics { type Output = (Graphics, (),      (),       ()); }
impl Capabilities for Compute  { type Output = ((),       Compute, (),       ()); }
impl Capabilities for Transfer { type Output = ((),       (),      Transfer, ()); }
impl Capabilities for Present  { type Output = ((),       (),      (),       Present); }

impl<T> Capabilities for (T,)
where
    T: TypeSelector,
    (T::First,):  SelectType,
    (T::Second,): SelectType,
    (T::Third,):  SelectType,
    (T::Fourth,): SelectType,
{
    type Output = (
        <(T::First,)  as SelectType>::Output,
        <(T::Second,) as SelectType>::Output,
        <(T::Third,)  as SelectType>::Output,
        <(T::Fourth,) as SelectType>::Output,
    );
}

impl<T1, T2> Capabilities for (T1, T2)
where
    T1: TypeSelector, T2: TypeSelector,
    (T1::First,  T2::First,):  SelectType,
    (T1::Second, T2::Second,): SelectType,
    (T1::Third,  T2::Third,):  SelectType,
    (T1::Fourth, T2::Fourth,): SelectType,
{
    type Output = (
        <(T1::First,  T2::First)  as SelectType>::Output,
        <(T1::Second, T2::Second) as SelectType>::Output,
        <(T1::Third,  T2::Third)  as SelectType>::Output,
        <(T1::Fourth, T2::Fourth) as SelectType>::Output,
    );
}

impl<T1, T2, T3> Capabilities for (T1, T2, T3)
where
    T1: TypeSelector, T2: TypeSelector, T3: TypeSelector,
    (T1::First,  T2::First,  T3::First):  SelectType,
    (T1::Second, T2::Second, T3::Second): SelectType,
    (T1::Third,  T2::Third,  T3::Third):  SelectType,
    (T1::Fourth, T2::Fourth, T3::Fourth): SelectType,
{
    type Output = (
        <(T1::First,  T2::First,  T3::First)  as SelectType>::Output,
        <(T1::Second, T2::Second, T3::Second) as SelectType>::Output,
        <(T1::Third,  T2::Third,  T3::Third)  as SelectType>::Output,
        <(T1::Fourth, T2::Fourth, T3::Fourth) as SelectType>::Output,
    );
}

impl<T1, T2, T3, T4> Capabilities for (T1, T2, T3, T4)
where
    T1: TypeSelector, T2: TypeSelector, T3: TypeSelector, T4: TypeSelector,
    (T1::First,  T2::First,  T3::First,  T4::First):  SelectType,
    (T1::Second, T2::Second, T3::Second, T4::Second): SelectType,
    (T1::Third,  T2::Third,  T3::Third,  T4::Third):  SelectType,
    (T1::Fourth, T2::Fourth, T3::Fourth, T4::Fourth): SelectType,
{
    type Output = (
        <(T1::First,  T2::First,  T3::First,  T4::First)  as SelectType>::Output,
        <(T1::Second, T2::Second, T3::Second, T4::Second) as SelectType>::Output,
        <(T1::Third,  T2::Third,  T3::Third,  T4::Third)  as SelectType>::Output,
        <(T1::Fourth, T2::Fourth, T3::Fourth, T4::Fourth) as SelectType>::Output,
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatcherDesc<C>
where C:         Capabilities,
      C::Output: ToCapabilities,
{
    pub priority:  types::Priority,
    _capabilities: std::marker::PhantomData<C>,
}

impl<C> DispatcherDesc<C>
where C:         Capabilities,
      C::Output: ToCapabilities,
{
    pub fn new() -> Self {
        Self {
            priority:      types::Priority::Medium,
            _capabilities: std::marker::PhantomData,
        }
    }

    pub fn with_priority(priority: types::Priority) -> Self {
        Self {
            priority,
            _capabilities: std::marker::PhantomData,
        }
    }
}

pub trait DispatcherList {
    type Output<'a, T: 'a + MonarchDispatcherInternal>;

    fn build_output<'a, T: MonarchDispatcherInternal>(
        internal_dispatchers: Vec<T>,
    ) -> Self::Output<'a, T>;

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)>;
}

impl<C> DispatcherList for DispatcherDesc<C>
where C:         Capabilities,
      C::Output: 'static + ToCapabilities,
{
    type Output<'a, T: 'a + MonarchDispatcherInternal> = (MonarchDispatcher<'a, T, C::Output>,);

    fn build_output<'a, T: MonarchDispatcherInternal>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<'a, T> {
        assert_eq!(internal_dispatchers.len(), 1, "Dispatcher list must have 1 element");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![ (types::DispatchCapabilities::from(C::Output::to_capabilities()), self.priority) ]
    }
}

impl<C> DispatcherList for (DispatcherDesc<C>,)
where C: Capabilities,
      C::Output: 'static + ToCapabilities,
{
    type Output<'a, T: 'a + MonarchDispatcherInternal> = (MonarchDispatcher<'a, T, C::Output>,);

    fn build_output<'a, T: MonarchDispatcherInternal>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<'a, T> {
        assert_eq!(internal_dispatchers.len(), 1, "Dispatcher list must have 1 element");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![ (types::DispatchCapabilities::from(C::Output::to_capabilities()), self.0.priority) ]
    }
}

impl<C1, C2> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
) where
    C1: Capabilities, C1::Output: 'static + ToCapabilities,
    C2: Capabilities, C2::Output: 'static + ToCapabilities,
{
    type Output<'a, T: 'a + MonarchDispatcherInternal> = (
        MonarchDispatcher<'a, T, C1::Output>,
        MonarchDispatcher<'a, T, C2::Output>,
    );

    fn build_output<'a, T: MonarchDispatcherInternal>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<'a, T> {
        assert_eq!(internal_dispatchers.len(), 2, "Dispatcher list must have 2 elements");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![
            (types::DispatchCapabilities::from(C1::Output::to_capabilities()), self.0.priority),
            (types::DispatchCapabilities::from(C2::Output::to_capabilities()), self.1.priority),
        ]
    }
}

/*
impl<'a, C1, C2, C3> DispatcherList<'a> for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
) where
    C1: Capabilities, C1::Output: 'a + ToCapabilities,
    C2: Capabilities, C2::Output: 'a + ToCapabilities,
    C3: Capabilities, C3::Output: 'a + ToCapabilities,
{
    type Output<T: 'a + MonarchDispatcherInternal<'a>> = (
        MonarchDispatcher<'a, T, C1::Output>,
        MonarchDispatcher<'a, T, C2::Output>,
        MonarchDispatcher<'a, T, C3::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal<'a>>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<T> {
        assert_eq!(internal_dispatchers.len(), 3, "Dispatcher list must have 3 elements");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![
            (types::DispatchCapabilities::from(C1::Output::to_capabilities()), self.0.priority),
            (types::DispatchCapabilities::from(C2::Output::to_capabilities()), self.1.priority),
            (types::DispatchCapabilities::from(C3::Output::to_capabilities()), self.2.priority),
        ]
    }
}

impl<'a, C1, C2, C3, C4> DispatcherList<'a> for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
) where
    C1: Capabilities, C1::Output: 'a + ToCapabilities,
    C2: Capabilities, C2::Output: 'a + ToCapabilities,
    C3: Capabilities, C3::Output: 'a + ToCapabilities,
    C4: Capabilities, C4::Output: 'a + ToCapabilities,
{
    type Output<T: 'a + MonarchDispatcherInternal<'a>> = (
        MonarchDispatcher<'a, T, C1::Output>,
        MonarchDispatcher<'a, T, C2::Output>,
        MonarchDispatcher<'a, T, C3::Output>,
        MonarchDispatcher<'a, T, C4::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal<'a>>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<T> {
        assert_eq!(internal_dispatchers.len(), 4, "Dispatcher list must have 4 elements");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![
            (types::DispatchCapabilities::from(C1::Output::to_capabilities()), self.0.priority),
            (types::DispatchCapabilities::from(C2::Output::to_capabilities()), self.1.priority),
            (types::DispatchCapabilities::from(C3::Output::to_capabilities()), self.2.priority),
            (types::DispatchCapabilities::from(C4::Output::to_capabilities()), self.3.priority),
        ]
    }
}

impl<'a, C1, C2, C3, C4, C5> DispatcherList<'a> for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
    DispatcherDesc<C5>,
) where
    C1: Capabilities, C1::Output: 'a + ToCapabilities,
    C2: Capabilities, C2::Output: 'a + ToCapabilities,
    C3: Capabilities, C3::Output: 'a + ToCapabilities,
    C4: Capabilities, C4::Output: 'a + ToCapabilities,
    C5: Capabilities, C5::Output: 'a + ToCapabilities,
{
    type Output<T: 'a + MonarchDispatcherInternal<'a>> = (
        MonarchDispatcher<'a, T, C1::Output>,
        MonarchDispatcher<'a, T, C2::Output>,
        MonarchDispatcher<'a, T, C3::Output>,
        MonarchDispatcher<'a, T, C4::Output>,
        MonarchDispatcher<'a, T, C5::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal<'a>>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<T> {
        assert_eq!(internal_dispatchers.len(), 5, "Dispatcher list must have 5 elements");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![
            (types::DispatchCapabilities::from(C1::Output::to_capabilities()), self.0.priority),
            (types::DispatchCapabilities::from(C2::Output::to_capabilities()), self.1.priority),
            (types::DispatchCapabilities::from(C3::Output::to_capabilities()), self.2.priority),
            (types::DispatchCapabilities::from(C4::Output::to_capabilities()), self.3.priority),
            (types::DispatchCapabilities::from(C5::Output::to_capabilities()), self.4.priority),
        ]
    }
}

impl<'a, C1, C2, C3, C4, C5, C6> DispatcherList<'a> for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
    DispatcherDesc<C5>,
    DispatcherDesc<C6>,
) where
    C1: Capabilities, C1::Output: 'a + ToCapabilities,
    C2: Capabilities, C2::Output: 'a + ToCapabilities,
    C3: Capabilities, C3::Output: 'a + ToCapabilities,
    C4: Capabilities, C4::Output: 'a + ToCapabilities,
    C5: Capabilities, C5::Output: 'a + ToCapabilities,
    C6: Capabilities, C6::Output: 'a + ToCapabilities,
{
    type Output<T: 'a + MonarchDispatcherInternal<'a>> = (
        MonarchDispatcher<'a, T, C1::Output>,
        MonarchDispatcher<'a, T, C2::Output>,
        MonarchDispatcher<'a, T, C3::Output>,
        MonarchDispatcher<'a, T, C4::Output>,
        MonarchDispatcher<'a, T, C5::Output>,
        MonarchDispatcher<'a, T, C6::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal<'a>>(
        mut internal_dispatchers: Vec<T>,
    ) -> Self::Output<T> {
        assert_eq!(internal_dispatchers.len(), 6, "Dispatcher list must have 6 elements");
        (
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            MonarchDispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
        )
    }

    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)> {
        vec![
            (types::DispatchCapabilities::from(C1::Output::to_capabilities()), self.0.priority),
            (types::DispatchCapabilities::from(C2::Output::to_capabilities()), self.1.priority),
            (types::DispatchCapabilities::from(C3::Output::to_capabilities()), self.2.priority),
            (types::DispatchCapabilities::from(C4::Output::to_capabilities()), self.3.priority),
            (types::DispatchCapabilities::from(C5::Output::to_capabilities()), self.4.priority),
            (types::DispatchCapabilities::from(C6::Output::to_capabilities()), self.5.priority),
        ]
    }
}
*/
