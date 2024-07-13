#[derive(Debug, Default)] pub struct Graphics;
#[derive(Debug, Default)] pub struct Compute;
#[derive(Debug, Default)] pub struct Transfer;
#[derive(Debug, Default)] pub struct Present;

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
impl<T> SelectType for ((),   (T,)) { type Output = T; }
impl<T> SelectType for ((T,), ())   { type Output = T; }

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
