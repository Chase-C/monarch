use crate::physical::{GamepadAxisKind, GamepadStick};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq)]
pub enum Axis {
    X,
    Y,
}

pub(crate) trait SignalValue: Copy {
    const ZERO: Self;

    fn magnitude(self) -> f32;
}

impl SignalValue for f32 {
    const ZERO: Self = 0.0;

    fn magnitude(self) -> f32 {
        self.abs()
    }
}

impl SignalValue for [f32; 2] {
    const ZERO: Self = [0.0, 0.0];

    fn magnitude(self) -> f32 {
        self[0].hypot(self[1])
    }
}

pub(super) fn remap_dead_zone_magnitude(
    magnitude: f32,
    dead_zone: f32,
    outer_dead_zone: f32,
) -> f32 {
    assert!(dead_zone + outer_dead_zone < 1.0);
    let magnitude = magnitude.clamp(0.0, 1.0);
    if magnitude <= dead_zone {
        0.0
    } else if magnitude >= 1.0 - outer_dead_zone {
        1.0
    } else {
        (magnitude - dead_zone) / (1.0 - dead_zone - outer_dead_zone)
    }
}

pub(super) fn scale_to_magnitude(
    value: [f32; 2],
    new_magnitude: f32,
) -> [f32; 2] {
    let old_magnitude = value.magnitude();
    if old_magnitude == 0.0 {
        [0.0, 0.0]
    } else {
        let scale = new_magnitude / old_magnitude;
        [value[0] * scale, value[1] * scale]
    }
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
        (GamepadStick::Other(id), Axis::X) => GamepadAxisKind::OtherStickX(id),
        (GamepadStick::Other(id), Axis::Y) => GamepadAxisKind::OtherStickY(id),
    }
}
