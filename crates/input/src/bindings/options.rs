use crate::state::InputState;

use super::button::{SustainedButtonInput, SustainedButtonInputState};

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
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PreconditionsRuntime {
    sources: Vec<SustainedButtonInputState>,
}
impl PreconditionsRuntime {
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
impl From<Preconditions> for PreconditionsRuntime {
    fn from(value: Preconditions) -> Self {
        Self {
            sources: value.sources.into_iter().map(SustainedButtonInputState::from).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BindingOptionsRuntime {
    priority: i32,
    preconditions: PreconditionsRuntime,
    satisfied: bool,
}
impl BindingOptionsRuntime {
    pub(crate) fn sample(
        &mut self,
        state: &InputState,
    ) {
        self.satisfied = self.preconditions.satisfied(state);
    }
    pub(crate) fn satisfied(&self) -> bool {
        self.satisfied
    }
    pub(crate) fn priority(&self) -> i32 {
        self.priority
    }
}
impl From<BindingOptions> for BindingOptionsRuntime {
    fn from(value: BindingOptions) -> Self {
        let satisfied = value.preconditions.sources.is_empty();
        Self {
            priority: value.priority,
            preconditions: PreconditionsRuntime::from(value.preconditions),
            satisfied,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ButtonBindingOptionsRuntime {
    priority: i32,
    preconditions: PreconditionsRuntime,
}
impl ButtonBindingOptionsRuntime {
    pub(crate) fn satisfied(
        &mut self,
        state: &InputState,
    ) -> bool {
        self.preconditions.satisfied(state)
    }
    pub(crate) fn priority(&self) -> i32 {
        self.priority
    }
}
impl From<ButtonBindingOptions> for ButtonBindingOptionsRuntime {
    fn from(value: ButtonBindingOptions) -> Self {
        Self {
            priority: value.priority,
            preconditions: PreconditionsRuntime::from(value.preconditions),
        }
    }
}
