use bitflags::bitflags;
use std::{error::Error, cmp::Ordering};

use crate::{
    MonarchPassRenderer,
    PassRendererVariant,
    types,
    vulkan::{ frame::VulkanFrame, pass_renderer::VulkanPassRenderer },
};

pub struct MonarchFrame<'a, G, C, T, P> {
    pub(crate) variant: FrameVariant<'a>,
    _phantom: std::marker::PhantomData<(G, C, T, P)>,
}

pub(crate) enum FrameVariant<'a> {
    Vulkan(VulkanFrame<'a>),
}

pub trait FrameType<'a> {
    type Output: InstantiatedFrame<'a>;
    const CAPABILITIES: Capabilities;
}

#[derive(Debug, Default)] pub struct Graphics;
#[derive(Debug, Default)] pub struct Compute;
#[derive(Debug, Default)] pub struct Transfer;
#[derive(Debug, Default)] pub struct Present;

pub struct All;
pub struct None;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Capabilities: u32 {
        const None     = 0x00;
        const Graphics = 0x01;
        const Compute  = 0x02;
        const Transfer = 0x04;
        const Present  = 0x08;
        const All      = 0x0E;
    }
}

impl PartialOrd for Capabilities {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Capabilities {
    fn cmp(&self, other: &Self) -> Ordering {
        let self_generality  = self.bits().count_ones();
        let other_generality = other.bits().count_ones();
        self_generality.cmp(&other_generality)
    }
}

pub trait InstantiatedFrame<'a> : private::VariantConstructable<'a> { }

pub(crate) mod private {
    pub struct VariantHolder<'a>(pub(crate) super::FrameVariant<'a>);

    pub trait VariantConstructable<'a> {
        fn from_variant(variant: VariantHolder<'a>) -> Self;
    }

    impl<'a, G, C, T, P> VariantConstructable<'a> for super::MonarchFrame<'a, G, C, T, P> {
        fn from_variant(variant: VariantHolder<'a>) -> Self {
            super::MonarchFrame {
                variant: variant.0,
                _phantom: std::marker::PhantomData,
            }
        }
    }
}

trait FirstType  { type Output where (Self::Output,): SelectType; }
trait SecondType { type Output; }
trait ThirdType  { type Output; }
trait FourthType { type Output; }

impl FirstType  for Graphics { type Output = (Graphics,); }
impl FirstType  for Compute  { type Output = (); }
impl FirstType  for Transfer { type Output = (); }
impl FirstType  for Present  { type Output = (); }

impl SecondType for Graphics { type Output = (); }
impl SecondType for Compute  { type Output = (Compute,); }
impl SecondType for Transfer { type Output = (); }
impl SecondType for Present  { type Output = (); }

impl ThirdType  for Graphics { type Output = (); }
impl ThirdType  for Compute  { type Output = (); }
impl ThirdType  for Transfer { type Output = (Transfer,); }
impl ThirdType  for Present  { type Output = (); }

impl FourthType for Graphics { type Output = (); }
impl FourthType for Compute  { type Output = (); }
impl FourthType for Transfer { type Output = (); }
impl FourthType for Present  { type Output = (Present,); }

trait SelectType {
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

trait Recombine {
    type Output where ((Self,),): SelectType;
}

impl Recombine for Graphics { type Output = (Graphics, (),      (),       ()); }
impl Recombine for Compute  { type Output = ((),       Compute, (),       ()); }
impl Recombine for Transfer { type Output = ((),       (),      Transfer, ()); }
impl Recombine for Present  { type Output = ((),       (),      (),       Present); }

impl<T> Recombine for (T,)
where
    T: FirstType + SecondType + ThirdType + FourthType,
    (<T as  FirstType>::Output,): SelectType,
    (<T as SecondType>::Output,): SelectType,
    (<T as  ThirdType>::Output,): SelectType,
    (<T as FourthType>::Output,): SelectType,
{
    type Output = (
        <(<T as  FirstType>::Output,) as SelectType>::Output,
        <(<T as SecondType>::Output,) as SelectType>::Output,
        <(<T as  ThirdType>::Output,) as SelectType>::Output,
        <(<T as FourthType>::Output,) as SelectType>::Output,
    );
}

/*
impl<T1, T2> Recombine for (T1, T2) {
    type Output = (
        <(<T1 as  FirstType>::Output, <T2 as  FirstType>::Output) as SelectType>::Output,
        <(<T1 as SecondType>::Output, <T2 as SecondType>::Output) as SelectType>::Output,
        <(<T1 as  ThirdType>::Output, <T2 as  ThirdType>::Output) as SelectType>::Output,
        <(<T1 as FourthType>::Output, <T2 as FourthType>::Output) as SelectType>::Output,
    );
}

impl<T1, T2, T3> Recombine for (T1, T2, T3) {
    type Output = (
        <(<T1 as  FirstType>::Output, <T2 as  FirstType>::Output, <T3 as  FirstType>::Output) as SelectType>::Output,
        <(<T1 as SecondType>::Output, <T2 as SecondType>::Output, <T3 as SecondType>::Output) as SelectType>::Output,
        <(<T1 as  ThirdType>::Output, <T2 as  ThirdType>::Output, <T3 as  ThirdType>::Output) as SelectType>::Output,
        <(<T1 as FourthType>::Output, <T2 as FourthType>::Output, <T3 as FourthType>::Output) as SelectType>::Output,
    );
}

impl<T1, T2, T3, T4> Recombine for (T1, T2, T3, T4) {
    type Output = (
        <(<T1 as  FirstType>::Output, <T2 as  FirstType>::Output, <T3 as  FirstType>::Output, <T4 as  FirstType>::Output) as SelectType>::Output,
        <(<T1 as SecondType>::Output, <T2 as SecondType>::Output, <T3 as SecondType>::Output, <T4 as SecondType>::Output) as SelectType>::Output,
        <(<T1 as  ThirdType>::Output, <T2 as  ThirdType>::Output, <T3 as  ThirdType>::Output, <T4 as  ThirdType>::Output) as SelectType>::Output,
        <(<T1 as FourthType>::Output, <T2 as FourthType>::Output, <T3 as FourthType>::Output, <T4 as FourthType>::Output) as SelectType>::Output,
    );
}
*/


//type Test = <(Graphics, Compute, Transfer, Present) as Recombine>::Output;
type Test = <(Graphics,) as Recombine>::Output;

fn test2() {
    let r: Test = (Graphics, (), (), ());
}

impl<'a, G, C, T, P> InstantiatedFrame<'a> for MonarchFrame<'a, G, C, T, P> { }

/*
 * Graphics, Compute, and Transfer implementations individually
 */

impl<'a> FrameType<'a> for Graphics {
    type Output = MonarchFrame<'a, Graphics, None, None, None>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for Compute {
    type Output = MonarchFrame<'a, None, Compute, None, None>;
    const CAPABILITIES: Capabilities = Capabilities::Compute;
}

impl<'a> FrameType<'a> for Transfer {
    type Output = MonarchFrame<'a, None, None, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::Transfer;
}

/*
 * Graphics + Transfer implementations
 */

impl<'a> FrameType<'a> for (Graphics, Transfer) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Transfer, Graphics) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

/*
 * Compute + Transfer implementations
 */

impl<'a> FrameType<'a> for (Compute, Transfer) {
    type Output = MonarchFrame<'a, None, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::Compute;
}

impl<'a> FrameType<'a> for (Transfer, Compute) {
    type Output = MonarchFrame<'a, None, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::Compute;
}

/*
 * Graphics + Compute implementations
 */

impl<'a> FrameType<'a> for (Graphics, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

/*
 * Graphics + Compute + Transfer implementations
 */

impl<'a> FrameType<'a> for (Graphics, Compute, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Transfer, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Graphics, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Transfer, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Compute, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Graphics, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, None>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

/*
 * Graphics + Present implementations
 */

impl<'a> FrameType<'a> for (Graphics, Present) {
    type Output = MonarchFrame<'a, Graphics, None, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Present, Graphics) {
    type Output = MonarchFrame<'a, Graphics, None, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

/*
 * Graphics + Present + Compute implementations
 */

impl<'a> FrameType<'a> for (Graphics, Present, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Compute, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Graphics, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Compute, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Graphics, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Present, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, None, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

/*
 * Graphics + Present + Transfer implementations
 */

impl<'a> FrameType<'a> for (Graphics, Present, Transfer) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Graphics, Transfer, Present) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Present, Graphics, Transfer) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Present, Transfer, Graphics) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Transfer, Graphics, Present) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

impl<'a> FrameType<'a> for (Transfer, Present, Graphics) {
    type Output = MonarchFrame<'a, Graphics, None, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::Graphics;
}

/*
 * Graphics + Present + Compute + Transfer implementations
 */

impl<'a> FrameType<'a> for (Graphics, Present, Compute, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Present, Transfer, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Compute, Present, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Compute, Transfer, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Transfer, Present, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Graphics, Transfer, Compute, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Graphics, Compute, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Graphics, Transfer, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Compute, Graphics, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Compute, Transfer, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Transfer, Graphics, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Present, Transfer, Compute, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Graphics, Present, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Graphics, Transfer, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Present, Graphics, Transfer) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Present, Transfer, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Transfer, Graphics, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Compute, Transfer, Present, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Graphics, Present, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Graphics, Compute, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Present, Graphics, Compute) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Present, Compute, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Compute, Graphics, Present) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}

impl<'a> FrameType<'a> for (Transfer, Compute, Present, Graphics) {
    type Output = MonarchFrame<'a, Graphics, Compute, Transfer, Present>;
    const CAPABILITIES: Capabilities = Capabilities::All;
}



pub struct FrameHolder<'a, T> {
    pub(crate) variant: FrameVariant<'a>,
    _phantom: std::marker::PhantomData<T>,
}







impl<'a, G, C, T, P> MonarchFrame<'a, G, C, T, P> {
    pub fn submit(
        self,
    ) -> Result<(), Box<dyn Error>> {
        match self.variant {
            FrameVariant::Vulkan(frame) => frame.submit(),
        }
    }
}

impl<'a, C, T, P> MonarchFrame<'a, Graphics, C, T, P> {
    pub fn begin_rendering(
        &self,
        desc: types::PassRendererDesc,
    ) -> Result<MonarchPassRenderer, Box<dyn Error>> {
        match &self.variant {
            FrameVariant::Vulkan(frame) => {
                let desc = desc.try_into()?;
                let render_pass = frame.begin_rendering(desc)?;
                Ok(MonarchPassRenderer(PassRendererVariant::Vulkan(render_pass)))
            }
        }
    }

    pub fn end_rendering(
        &self,
        pass_renderer: MonarchPassRenderer,
    ) -> Result<(), Box<dyn Error>> {
        match &self.variant {
            FrameVariant::Vulkan(frame) => {
                let pass_renderer: VulkanPassRenderer = pass_renderer.try_into()?;
                frame.end_rendering(pass_renderer)
            }
        }
    }
}

impl<'a, G, T, P> MonarchFrame<'a, G, Compute, T, P> {
}

impl<'a, G, C, P> MonarchFrame<'a, G, C, Transfer, P> {
}

impl<'a, G, C, T> MonarchFrame<'a, G, C, T, Present> {
    pub fn swapchain_image(&self) -> types::Handle<types::Texture> {
        match &self.variant {
            FrameVariant::Vulkan(frame) => frame.swapchain.as_ref().unwrap().swapchain_image.image_handle,
        }
    }
}
