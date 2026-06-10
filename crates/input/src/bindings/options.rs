use crate::state::InputState;

use super::button::SustainedButtonInput;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preconditions {
    sources: Vec<SustainedButtonInput>,
}
impl Preconditions {
    pub fn all<I, S>(sources: I) -> Self
    where
        S: Into<SustainedButtonInput>,
        I: IntoIterator<Item = S>,
    {
        Self {
            sources: sources.into_iter().map(Into::into).collect(),
        }
    }
    pub fn sources(&self) -> &[SustainedButtonInput] {
        &self.sources
    }
    pub(crate) fn satisfied(
        &mut self,
        state: &InputState,
    ) -> bool {
        let mut satisfied = true;
        for source in &mut self.sources {
            satisfied &= source.pressed(state);
        }
        satisfied
    }
}
impl From<SustainedButtonInput> for Preconditions {
    fn from(value: SustainedButtonInput) -> Self {
        Self { sources: vec![value] }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingOptions {
    priority: i32,
    preconditions: Preconditions,
}
impl Default for BindingOptions {
    fn default() -> Self {
        Self {
            priority: 0,
            preconditions: Preconditions::default(),
        }
    }
}
impl BindingOptions {
    pub fn priority(
        mut self,
        priority: i32,
    ) -> Self {
        self.priority = priority;
        self
    }
    pub fn preconditions(
        mut self,
        preconditions: Preconditions,
    ) -> Self {
        self.preconditions = preconditions;
        self
    }
    pub fn priority_value(&self) -> i32 {
        self.priority
    }
    pub fn preconditions_value(&self) -> &Preconditions {
        &self.preconditions
    }
    pub(crate) fn satisfied(
        &mut self,
        state: &InputState,
    ) -> bool {
        self.preconditions.satisfied(state)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ButtonBindingOptions {
    priority: i32,
    preconditions: Preconditions,
}
impl Default for ButtonBindingOptions {
    fn default() -> Self {
        Self {
            priority: 0,
            preconditions: Preconditions::default(),
        }
    }
}
impl ButtonBindingOptions {
    pub fn priority(
        mut self,
        priority: i32,
    ) -> Self {
        self.priority = priority;
        self
    }
    pub fn preconditions(
        mut self,
        preconditions: Preconditions,
    ) -> Self {
        self.preconditions = preconditions;
        self
    }
    pub fn priority_value(&self) -> i32 {
        self.priority
    }
    pub fn preconditions_value(&self) -> &Preconditions {
        &self.preconditions
    }
    pub(crate) fn satisfied(
        &mut self,
        state: &InputState,
    ) -> bool {
        self.preconditions.satisfied(state)
    }
}
