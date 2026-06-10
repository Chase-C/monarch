use std::marker::PhantomData;

use crate::action::InputActions;
use crate::bindings::{
    AxisBinding1D, AxisBinding2D, AxisBindingRuntime1D, AxisBindingRuntime2D, ButtonBinding, ButtonBindingRuntime,
    DeltaBinding1D, DeltaBinding2D, DeltaBindingRuntime1D, DeltaBindingRuntime2D, TriggerBinding,
    TriggerBindingRuntime,
};

use super::{ActionConfig, ButtonActionConfig, DeltaActionConfig, InputMap, LevelActionConfig, same_action};

pub struct MapBuilder<'a, A: InputActions> {
    pub(super) map: &'a mut InputMap<A>,
    next_button_order: usize,
}
impl<'a, A: InputActions> MapBuilder<'a, A> {
    pub(super) fn new(map: &'a mut InputMap<A>) -> Self {
        Self {
            map,
            next_button_order: 0,
        }
    }
    pub fn button(
        &mut self,
        action: A,
    ) -> ButtonActionBuilder<'_, A> {
        ButtonActionBuilder {
            inner: ActionBuilder::new(self.map, action),
            next_button_order: &mut self.next_button_order,
        }
    }
    pub fn trigger(
        &mut self,
        action: A,
    ) -> TriggerActionBuilder<'_, A> {
        TriggerActionBuilder(ActionBuilder::new(self.map, action))
    }
    pub fn axis1d(
        &mut self,
        action: A,
    ) -> Axis1DActionBuilder<'_, A> {
        Axis1DActionBuilder(ActionBuilder::new(self.map, action))
    }
    pub fn axis2d(
        &mut self,
        action: A,
    ) -> Axis2DActionBuilder<'_, A> {
        Axis2DActionBuilder(ActionBuilder::new(self.map, action))
    }
    pub fn delta1d(
        &mut self,
        action: A,
    ) -> Delta1DActionBuilder<'_, A> {
        Delta1DActionBuilder(ActionBuilder::new(self.map, action))
    }
    pub fn delta2d(
        &mut self,
        action: A,
    ) -> Delta2DActionBuilder<'_, A> {
        Delta2DActionBuilder(ActionBuilder::new(self.map, action))
    }
}

struct ActionBuilder<'a, A: InputActions, F: BuilderFamily<A>> {
    map: &'a mut InputMap<A>,
    action: A,
    family: PhantomData<F>,
}
impl<'a, A, F> ActionBuilder<'a, A, F>
where
    A: InputActions,
    F: BuilderFamily<A>,
{
    fn new(
        map: &'a mut InputMap<A>,
        action: A,
    ) -> Self {
        Self {
            map,
            action,
            family: PhantomData,
        }
    }
    fn config(&mut self) -> Option<&mut F::Config> {
        let action = self.action;
        F::configs(self.map)
            .iter_mut()
            .find(|cfg| same_action(cfg.action(), action))
    }
    fn bind(
        mut self,
        binding: <F::Config as ActionConfig<A>>::Runtime,
    ) -> Self {
        if let Some(cfg) = self.config() {
            cfg.bindings_mut().push(binding);
        }
        self
    }
    fn clear(mut self) -> Self {
        if let Some(cfg) = self.config() {
            cfg.bindings_mut().clear();
        }
        self
    }
    fn events(
        mut self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self.config() {
            *cfg.events_mut() = on;
        }
        self
    }
}

pub struct ButtonActionBuilder<'a, A: InputActions> {
    inner: ActionBuilder<'a, A, ButtonFamily>,
    next_button_order: &'a mut usize,
}
impl<'a, A: InputActions> ButtonActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<ButtonBinding>,
    ) -> Self {
        let mut binding = ButtonBindingRuntime::from(binding.into());
        binding.set_declaration_order(*self.next_button_order);
        *self.next_button_order += 1;
        Self {
            inner: self.inner.bind(binding),
            next_button_order: self.next_button_order,
        }
    }
    pub fn clear(self) -> Self {
        Self {
            inner: self.inner.clear(),
            next_button_order: self.next_button_order,
        }
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        Self {
            inner: self.inner.events(on),
            next_button_order: self.next_button_order,
        }
    }
}

// `bind`/`clear`/`events` are forwarded by hand rather than macro-generated so misuse
// diagnostics point at ordinary code (see tests/ui/bare_keycode_bind.rs).
pub struct TriggerActionBuilder<'a, A: InputActions>(ActionBuilder<'a, A, TriggerFamily>);
impl<'a, A: InputActions> TriggerActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<TriggerBinding>,
    ) -> Self {
        Self(self.0.bind(TriggerBindingRuntime::from(binding.into())))
    }
    pub fn clear(self) -> Self {
        Self(self.0.clear())
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        Self(self.0.events(on))
    }
}

pub struct Axis1DActionBuilder<'a, A: InputActions>(ActionBuilder<'a, A, Axis1DFamily>);
impl<'a, A: InputActions> Axis1DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<AxisBinding1D>,
    ) -> Self {
        Self(self.0.bind(AxisBindingRuntime1D::from(binding.into())))
    }
    pub fn clear(self) -> Self {
        Self(self.0.clear())
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        Self(self.0.events(on))
    }
}

pub struct Axis2DActionBuilder<'a, A: InputActions>(ActionBuilder<'a, A, Axis2DFamily>);
impl<'a, A: InputActions> Axis2DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<AxisBinding2D>,
    ) -> Self {
        Self(self.0.bind(AxisBindingRuntime2D::from(binding.into())))
    }
    pub fn clear(self) -> Self {
        Self(self.0.clear())
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        Self(self.0.events(on))
    }
}

pub struct Delta1DActionBuilder<'a, A: InputActions>(ActionBuilder<'a, A, Delta1DFamily>);
impl<'a, A: InputActions> Delta1DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<DeltaBinding1D>,
    ) -> Self {
        Self(self.0.bind(DeltaBindingRuntime1D::from(binding.into())))
    }
    pub fn clear(self) -> Self {
        Self(self.0.clear())
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        Self(self.0.events(on))
    }
}

pub struct Delta2DActionBuilder<'a, A: InputActions>(ActionBuilder<'a, A, Delta2DFamily>);
impl<'a, A: InputActions> Delta2DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<DeltaBinding2D>,
    ) -> Self {
        Self(self.0.bind(DeltaBindingRuntime2D::from(binding.into())))
    }
    pub fn clear(self) -> Self {
        Self(self.0.clear())
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        Self(self.0.events(on))
    }
}

/// Maps a builder family to the `InputMap` storage holding its action configs.
trait BuilderFamily<A: InputActions> {
    type Config: ActionConfig<A>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config>;
}

struct ButtonFamily;
struct TriggerFamily;
struct Axis1DFamily;
struct Axis2DFamily;
struct Delta1DFamily;
struct Delta2DFamily;

impl<A: InputActions> BuilderFamily<A> for ButtonFamily {
    type Config = ButtonActionConfig<A>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config> {
        &mut map.buttons
    }
}

impl<A: InputActions> BuilderFamily<A> for TriggerFamily {
    type Config = LevelActionConfig<A, TriggerBindingRuntime, f32>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config> {
        &mut map.triggers
    }
}

impl<A: InputActions> BuilderFamily<A> for Axis1DFamily {
    type Config = LevelActionConfig<A, AxisBindingRuntime1D, f32>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config> {
        &mut map.axes1d
    }
}

impl<A: InputActions> BuilderFamily<A> for Axis2DFamily {
    type Config = LevelActionConfig<A, AxisBindingRuntime2D, [f32; 2]>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config> {
        &mut map.axes2d
    }
}

impl<A: InputActions> BuilderFamily<A> for Delta1DFamily {
    type Config = DeltaActionConfig<A, DeltaBindingRuntime1D, f32>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config> {
        &mut map.deltas1d
    }
}

impl<A: InputActions> BuilderFamily<A> for Delta2DFamily {
    type Config = DeltaActionConfig<A, DeltaBindingRuntime2D, [f32; 2]>;

    fn configs(map: &mut InputMap<A>) -> &mut Vec<Self::Config> {
        &mut map.deltas2d
    }
}
