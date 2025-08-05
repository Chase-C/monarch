use crate::{
    types,
    Api,
    Dispatcher,
};

/// Zero-sized type marker for graphics dispatch capabilities.
///
/// Graphics dispatchers can execute vertex shaders, fragment shaders, and draw commands.
/// They are used for traditional rasterization-based rendering pipelines.
#[derive(Debug, Default)] pub struct Graphics;
/// Zero-sized type marker for compute dispatch capabilities.
///
/// Compute dispatchers execute compute shaders for general-purpose GPU computing.
/// They run outside of the graphics pipeline and can be used for tasks like
/// physics simulations, image processing, or data transformations.
#[derive(Debug, Default)] pub struct Compute;
/// Zero-sized type marker for transfer dispatch capabilities.
///
/// Transfer dispatchers handle memory operations like copying data between
/// buffers, uploading textures, and other data movement operations.
/// They typically have dedicated hardware queues optimized for memory bandwidth.
#[derive(Debug, Default)] pub struct Transfer;
/// Zero-sized type marker for presentation dispatch capabilities.
///
/// Present dispatchers handle displaying rendered frames to the screen.
/// They manage swapchain presentation and are often combined with graphics
/// capabilities on the same queue family.
#[derive(Debug, Default)] pub struct Present;

/// Converts capability marker types to runtime dispatch capabilities.
///
/// This trait allows zero-sized capability markers to be converted to
/// the bitflag representation used by the underlying graphics API.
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

/// Type-level programming trait for selecting capability types.
///
/// Maps each capability type to a specific position in a 4-tuple,
/// enabling compile-time capability combination and type resolution.
/// This is used internally by the capability combination system.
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

/// Type-level selection trait for extracting non-unit types from tuples.
///
/// Used to collapse capability tuples by selecting the first non-() type
/// found in each position. This enables clean capability combination at the type level.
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

/// Converts capability specifications to 4-tuple capability representations.
///
/// This trait handles both individual capabilities and capability combinations,
/// mapping them to the standard (Graphics, Compute, Transfer, Present) tuple format
/// used throughout the dispatch system.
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

/// Type-safe dispatcher descriptor specifying capabilities and priority.
///
/// This descriptor defines the requirements for creating a dispatcher with
/// specific GPU capabilities. The capability type `C` is resolved at compile-time
/// to ensure type safety when using the resulting dispatcher.
///
/// # Type Parameters
///
/// * `C` - Capability specification (e.g., `Graphics`, `(Graphics, Compute)`, etc.)
///
/// # Examples
///
/// ```ignore
/// // Graphics-only dispatcher
/// let desc = DispatcherDesc::<Graphics>::new();
///
/// // Combined graphics and compute dispatcher
/// let desc = DispatcherDesc::<(Graphics, Compute)>::with_priority(Priority::High);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatcherDesc<C>
where C:         Capabilities,
      C::Output: ToCapabilities,
{
    /// Execution priority for this dispatcher's commands
    pub priority:  types::Priority,
    /// Phantom data to encode capability types at compile time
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

/// Trait for types that represent lists of dispatcher descriptors.
///
/// This trait enables creating multiple dispatchers with different capabilities
/// and provides a unified interface for device creation. It handles the mapping
/// from descriptor lists to actual dispatcher instances.
///
/// # Type Parameters
///
/// * `A` - The graphics API implementation (e.g., VulkanApi)
pub trait DispatcherList {
    /// The output type containing created dispatchers
    type Output<A: Api>;

    /// Constructs the output from internal API-specific dispatchers
    fn build_output<A: Api>(
        internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A>;

    /// Returns the capabilities and priorities required by this dispatcher list
    fn requested_capabilities(
        &self,
    ) -> Vec<(types::DispatchCapabilities, types::Priority)>;
}

impl<C> DispatcherList for DispatcherDesc<C>
where C:         Capabilities,
      C::Output: 'static + ToCapabilities,
{
    type Output<A: Api> = (Dispatcher<A, C::Output>,);

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 1, "Dispatcher list must have 1 element");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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
    type Output<A: Api> = (Dispatcher<A, C::Output>,);

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 1, "Dispatcher list must have 1 element");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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
    type Output<A: Api> = (
        Dispatcher<A, C1::Output>,
        Dispatcher<A, C2::Output>,
    );

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 2, "Dispatcher list must have 2 elements");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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

impl<C1, C2, C3> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
) where
    C1: Capabilities, C1::Output: ToCapabilities,
    C2: Capabilities, C2::Output: ToCapabilities,
    C3: Capabilities, C3::Output: ToCapabilities,
{
    type Output<A: Api> = (
        Dispatcher<A, C1::Output>,
        Dispatcher<A, C2::Output>,
        Dispatcher<A, C3::Output>,
    );

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 3, "Dispatcher list must have 3 elements");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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

impl<C1, C2, C3, C4> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
) where
    C1: Capabilities, C1::Output: ToCapabilities,
    C2: Capabilities, C2::Output: ToCapabilities,
    C3: Capabilities, C3::Output: ToCapabilities,
    C4: Capabilities, C4::Output: ToCapabilities,
{
    type Output<A: Api> = (
        Dispatcher<A, C1::Output>,
        Dispatcher<A, C2::Output>,
        Dispatcher<A, C3::Output>,
        Dispatcher<A, C4::Output>,
    );

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 4, "Dispatcher list must have 4 elements");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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

impl<C1, C2, C3, C4, C5> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
    DispatcherDesc<C5>,
) where
    C1: Capabilities, C1::Output: ToCapabilities,
    C2: Capabilities, C2::Output: ToCapabilities,
    C3: Capabilities, C3::Output: ToCapabilities,
    C4: Capabilities, C4::Output: ToCapabilities,
    C5: Capabilities, C5::Output: ToCapabilities,
{
    type Output<A: Api> = (
        Dispatcher<A, C1::Output>,
        Dispatcher<A, C2::Output>,
        Dispatcher<A, C3::Output>,
        Dispatcher<A, C4::Output>,
        Dispatcher<A, C5::Output>,
    );

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 5, "Dispatcher list must have 5 elements");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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

impl<C1, C2, C3, C4, C5, C6> DispatcherList for (
    DispatcherDesc<C1>,
    DispatcherDesc<C2>,
    DispatcherDesc<C3>,
    DispatcherDesc<C4>,
    DispatcherDesc<C5>,
    DispatcherDesc<C6>,
) where
    C1: Capabilities, C1::Output: ToCapabilities,
    C2: Capabilities, C2::Output: ToCapabilities,
    C3: Capabilities, C3::Output: ToCapabilities,
    C4: Capabilities, C4::Output: ToCapabilities,
    C5: Capabilities, C5::Output: ToCapabilities,
    C6: Capabilities, C6::Output: ToCapabilities,
{
    type Output<A: Api> = (
        Dispatcher<A, C1::Output>,
        Dispatcher<A, C2::Output>,
        Dispatcher<A, C3::Output>,
        Dispatcher<A, C4::Output>,
        Dispatcher<A, C5::Output>,
        Dispatcher<A, C6::Output>,
    );

    fn build_output<A: Api>(
        mut internal_dispatchers: Vec<A::Dispatcher>,
    ) -> Self::Output<A> {
        assert_eq!(internal_dispatchers.len(), 6, "Dispatcher list must have 6 elements");
        (
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
            Dispatcher { internal: internal_dispatchers.remove(0), capabilities: std::marker::PhantomData },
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
