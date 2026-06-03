use std::time::Duration;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ActionKind {
    Discrete,
    Trigger,
    AxisLevel,
    AxisDelta,
    VectorLevel,
    VectorDelta,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Phase {
    Activated,
    Deactivated,
    Changed,
}

pub trait ActionStorage<A>: Default {
    fn set_discrete(
        &mut self,
        action: A,
        current: bool,
        pressed: bool,
        released: bool,
    );

    fn set_f32(
        &mut self,
        _action: A,
        _value: f32,
    ) {
    }

    fn set_vec2(
        &mut self,
        _action: A,
        _value: [f32; 2],
    ) {
    }
}

pub trait ActionEvent<A> {
    fn discrete(
        action: A,
        phase: Phase,
        timestamp: Duration,
    ) -> Self;

    fn f32(
        _action: A,
        _phase: Phase,
        _value: f32,
        _timestamp: Duration,
    ) -> Self
    where
        Self: Sized,
    {
        panic!("f32 events are not implemented for this InputActions type")
    }

    fn vec2(
        _action: A,
        _phase: Phase,
        _value: [f32; 2],
        _timestamp: Duration,
    ) -> Self
    where
        Self: Sized,
    {
        panic!("vec2 events are not implemented for this InputActions type")
    }
}

pub trait InputActions: Copy + 'static {
    type Storage: ActionStorage<Self> + Default;
    type Event: ActionEvent<Self>;
    fn kind(self) -> ActionKind;
    fn variants() -> &'static [Self];
}
