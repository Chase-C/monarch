use crate::physical::{GamepadAxisKind, GamepadStick};

mod one_d;
mod two_d;

pub use one_d::{AxisBinding1D, AxisOptions1D, AxisSource1D};
pub use two_d::{AxisBinding2D, AxisClamp2D, AxisOptions2D, AxisSource2D, DeadZone2D};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum Axis {
    X,
    Y,
}

pub(crate) fn magnitude(value: [f32; 2]) -> f32 {
    value[0].hypot(value[1])
}

pub(super) fn assert_dead_zone(value: f32) {
    assert!(value.is_finite() && (0.0..=1.0).contains(&value));
}

pub(super) fn validate_axis_dead_zones(
    dead_zone: f32,
    outer_dead_zone: f32,
) {
    assert_dead_zone(dead_zone);
    assert_dead_zone(outer_dead_zone);
    assert!(dead_zone + outer_dead_zone < 1.0);
}

pub(super) fn stick_axis_kind(
    stick: GamepadStick,
    axis: Axis,
) -> GamepadAxisKind {
    match (stick, axis) {
        (GamepadStick::Left, Axis::X) => GamepadAxisKind::LeftStickX,
        (GamepadStick::Left, Axis::Y) => GamepadAxisKind::LeftStickY,
        (GamepadStick::Right, Axis::X) => GamepadAxisKind::RightStickX,
        (GamepadStick::Right, Axis::Y) => GamepadAxisKind::RightStickY,
        (GamepadStick::Other(id), _) => GamepadAxisKind::Other(id),
    }
}
