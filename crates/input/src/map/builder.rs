use crate::action::InputActions;
use crate::bindings::{
    AxisBinding1D, AxisBinding2D, AxisBindingRuntime1D, AxisBindingRuntime2D, ButtonBinding, ButtonBindingRuntime,
    DeltaBinding1D, DeltaBinding2D, DeltaBindingRuntime1D, DeltaBindingRuntime2D, TriggerBinding,
    TriggerBindingRuntime,
};

use super::{InputMap, same_action};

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
            map: self.map,
            next_button_order: &mut self.next_button_order,
            action,
        }
    }
    pub fn trigger(
        &mut self,
        action: A,
    ) -> TriggerActionBuilder<'_, A> {
        TriggerActionBuilder {
            map: self.map,
            action,
        }
    }
    pub fn axis1d(
        &mut self,
        action: A,
    ) -> Axis1DActionBuilder<'_, A> {
        Axis1DActionBuilder {
            map: self.map,
            action,
        }
    }
    pub fn axis2d(
        &mut self,
        action: A,
    ) -> Axis2DActionBuilder<'_, A> {
        Axis2DActionBuilder {
            map: self.map,
            action,
        }
    }
    pub fn delta1d(
        &mut self,
        action: A,
    ) -> Delta1DActionBuilder<'_, A> {
        Delta1DActionBuilder {
            map: self.map,
            action,
        }
    }
    pub fn delta2d(
        &mut self,
        action: A,
    ) -> Delta2DActionBuilder<'_, A> {
        Delta2DActionBuilder {
            map: self.map,
            action,
        }
    }
}

pub struct ButtonActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    next_button_order: &'a mut usize,
    action: A,
}
impl<'a, A: InputActions> ButtonActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<ButtonBinding>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .buttons
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            let mut binding = ButtonBindingRuntime::from(binding.into());
            binding.set_declaration_order(*self.next_button_order);
            *self.next_button_order += 1;
            cfg.bindings.push(binding);
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .buttons
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .buttons
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}

pub struct TriggerActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> TriggerActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<TriggerBinding>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .triggers
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(TriggerBindingRuntime::from(binding.into()));
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .triggers
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .triggers
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}

pub struct Axis1DActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> Axis1DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<AxisBinding1D>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .axes1d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(AxisBindingRuntime1D::from(binding.into()));
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .axes1d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .axes1d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}

pub struct Axis2DActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> Axis2DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<AxisBinding2D>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .axes2d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(AxisBindingRuntime2D::from(binding.into()));
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .axes2d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .axes2d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}

pub struct Delta1DActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> Delta1DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<DeltaBinding1D>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .deltas1d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(DeltaBindingRuntime1D::from(binding.into()));
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .deltas1d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .deltas1d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}

pub struct Delta2DActionBuilder<'a, A: InputActions> {
    map: &'a mut InputMap<A>,
    action: A,
}
impl<'a, A: InputActions> Delta2DActionBuilder<'a, A> {
    pub fn bind(
        self,
        binding: impl Into<DeltaBinding2D>,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .deltas2d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.push(DeltaBindingRuntime2D::from(binding.into()));
        }
        self
    }
    pub fn clear(self) -> Self {
        if let Some(cfg) = self
            .map
            .deltas2d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.bindings.clear();
        }
        self
    }
    pub fn events(
        self,
        on: bool,
    ) -> Self {
        if let Some(cfg) = self
            .map
            .deltas2d
            .iter_mut()
            .find(|cfg| same_action(cfg.action, self.action))
        {
            cfg.events = on;
        }
        self
    }
}
