use bitflags::bitflags;

use crate::{
    types,
    MonarchDispatcher,
    MonarchDispatcherInternal,
};

#[derive(Debug, Default)] pub struct Graphics;
#[derive(Debug, Default)] pub struct Compute;
#[derive(Debug, Default)] pub struct Transfer;
#[derive(Debug, Default)] pub struct Present;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CapabilityFlags: u32 {
        const Empty     = 0x0;
        const Graphics  = 0x1;
        const Compute   = 0x2;
        const Transfer  = 0x4;
    }
}

trait ToFlags {
    fn to_flags() -> CapabilityFlags;
}

impl<T> ToFlags for (Graphics, (), (), T) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics }
}

impl ToFlags for ((), Compute, (), ()) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Compute }
}

impl ToFlags for ((), (), Transfer, ()) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Transfer }
}

impl<T> ToFlags for (Graphics, Compute, (), T) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics | CapabilityFlags::Compute }
}

impl<T> ToFlags for (Graphics, (), Transfer, T) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics | CapabilityFlags::Transfer }
}

impl ToFlags for ((), Compute, Transfer, ()) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Compute | CapabilityFlags::Transfer }
}

impl<T> ToFlags for (Graphics, Compute, Transfer, T) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics | CapabilityFlags::Compute | CapabilityFlags::Transfer }
}

impl ToFlags for ((), (), (), Present) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics }
}

impl ToFlags for ((), Compute, (), Present) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics | CapabilityFlags::Compute }
}

impl ToFlags for ((), (), Transfer, Present) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics | CapabilityFlags::Transfer }
}

impl ToFlags for ((), Compute, Transfer, Present) {
    fn to_flags() -> CapabilityFlags { CapabilityFlags::Graphics | CapabilityFlags::Compute | CapabilityFlags::Transfer }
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
      C::Output: ToFlags,
{
    pub priority:  types::Priority,
    _capabilities: std::marker::PhantomData<C>,
}

impl<C> DispatcherDesc<C>
where C:         Capabilities,
      C::Output: ToFlags,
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
    type Output<T: MonarchDispatcherInternal>;

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T>;
}

impl<C> DispatcherList for DispatcherDesc<C>
where C:         Capabilities,
      C::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (MonarchDispatcher<T, C::Output>,);

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (MonarchDispatcher {
            internal:     mapper(CapabilityFlags::from(C::Output::to_flags())),
            capabilities: std::marker::PhantomData,
        },)
    }
}

impl<C> DispatcherList for (DispatcherDesc<C>,)
where C: Capabilities,
      C::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (MonarchDispatcher<T, C::Output>,);

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (MonarchDispatcher {
            internal:     mapper(CapabilityFlags::from(C::Output::to_flags())),
            capabilities: std::marker::PhantomData,
        },)
    }
}

impl<C1, C2> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
) where
    C1: Capabilities, C1::Output: ToFlags,
    C2: Capabilities, C2::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (
        MonarchDispatcher<T, C1::Output>,
        MonarchDispatcher<T, C2::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C1::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C2::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
        )
    }
}

impl<C1, C2, C3> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
) where
    C1: Capabilities, C1::Output: ToFlags,
    C2: Capabilities, C2::Output: ToFlags,
    C3: Capabilities, C3::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (
        MonarchDispatcher<T, C1::Output>,
        MonarchDispatcher<T, C2::Output>,
        MonarchDispatcher<T, C3::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C1::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C2::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C3::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
        )
    }
}

impl<C1, C2, C3, C4> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
) where
    C1: Capabilities, C1::Output: ToFlags,
    C2: Capabilities, C2::Output: ToFlags,
    C3: Capabilities, C3::Output: ToFlags,
    C4: Capabilities, C4::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (
        MonarchDispatcher<T, C1::Output>,
        MonarchDispatcher<T, C2::Output>,
        MonarchDispatcher<T, C3::Output>,
        MonarchDispatcher<T, C4::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C1::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C2::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C3::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C4::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
        )
    }
}

impl<C1, C2, C3, C4, C5> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
    DispatcherDesc<C5>,
) where
    C1: Capabilities, C1::Output: ToFlags,
    C2: Capabilities, C2::Output: ToFlags,
    C3: Capabilities, C3::Output: ToFlags,
    C4: Capabilities, C4::Output: ToFlags,
    C5: Capabilities, C5::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (
        MonarchDispatcher<T, C1::Output>,
        MonarchDispatcher<T, C2::Output>,
        MonarchDispatcher<T, C3::Output>,
        MonarchDispatcher<T, C4::Output>,
        MonarchDispatcher<T, C5::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C1::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C2::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C3::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C4::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C5::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
        )
    }
}

impl<C1, C2, C3, C4, C5, C6> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
    DispatcherDesc<C5>,
    DispatcherDesc<C6>,
) where
    C1: Capabilities, C1::Output: ToFlags,
    C2: Capabilities, C2::Output: ToFlags,
    C3: Capabilities, C3::Output: ToFlags,
    C4: Capabilities, C4::Output: ToFlags,
    C5: Capabilities, C5::Output: ToFlags,
    C6: Capabilities, C6::Output: ToFlags,
{
    type Output<T: MonarchDispatcherInternal> = (
        MonarchDispatcher<T, C1::Output>,
        MonarchDispatcher<T, C2::Output>,
        MonarchDispatcher<T, C3::Output>,
        MonarchDispatcher<T, C4::Output>,
        MonarchDispatcher<T, C5::Output>,
        MonarchDispatcher<T, C6::Output>,
    );

    fn build_output<T: MonarchDispatcherInternal>(
        mapper: fn(capabilities: CapabilityFlags) -> T,
    ) -> Self::Output<T> {
        (
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C1::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C2::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C3::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C4::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C5::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
            MonarchDispatcher {
                internal:     mapper(CapabilityFlags::from(C6::Output::to_flags())),
                capabilities: std::marker::PhantomData,
            },
        )
    }
}
