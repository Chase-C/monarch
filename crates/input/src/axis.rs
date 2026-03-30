use crate::binding::{AxisCurve, Binding};

/// Process an `f32` value through the axis pipeline.
///
/// Order: dead zone (combined inner+outer) → curve → sensitivity → invert → clamp.
pub(crate) fn process_f32(value: f32, binding: &Binding, signed: bool) -> f32 {
    let inner = binding.dead_zone.unwrap_or(0.0);
    let outer = binding.outer_dead_zone.unwrap_or(1.0);

    let mut v = apply_dead_zone_f32(value, inner, outer, signed);
    v = apply_curve(v, binding.curve);
    if let Some(s) = binding.sensitivity {
        v *= s;
    }
    if binding.invert {
        v = -v;
    }
    if let Some((min, max)) = binding.clamp {
        v = v.clamp(min, max);
    }
    v
}

/// Process an `[f32; 2]` value through the axis pipeline.
///
/// Order: dead zone (combined inner+outer) → curve → sensitivity → invert → clamp → normalize.
pub(crate) fn process_f32x2(value: [f32; 2], binding: &Binding) -> [f32; 2] {
    let inner = binding.dead_zone.unwrap_or(0.0);
    let inner_per_axis = binding.dead_zone_per_axis;
    let outer = binding.outer_dead_zone.unwrap_or(1.0);

    // Dead zone: combined inner + outer in a single remapping step
    let mut v = if let Some(per_axis_threshold) = inner_per_axis {
        [
            apply_dead_zone_f32(value[0], per_axis_threshold, outer, true),
            apply_dead_zone_f32(value[1], per_axis_threshold, outer, true),
        ]
    } else {
        apply_dead_zone_radial(value, inner, outer)
    };

    // Curve (per-axis)
    v = [apply_curve(v[0], binding.curve), apply_curve(v[1], binding.curve)];

    // Sensitivity
    if let Some(s) = binding.sensitivity {
        v = [v[0] * s, v[1] * s];
    }

    // Invert
    if binding.invert {
        v = [-v[0], -v[1]];
    }
    if binding.invert_x {
        v[0] = -v[0];
    }
    if binding.invert_y {
        v[1] = -v[1];
    }

    // Clamp (per-axis)
    if let Some((min, max)) = binding.clamp {
        v = [v[0].clamp(min, max), v[1].clamp(min, max)];
    }

    // Normalize (clamp vector length to 1.0)
    if binding.do_normalize {
        v = apply_normalize(v);
    }

    v
}

/// Combined inner + outer dead zone remapping for a scalar value.
///
/// - `|value| < inner` → `0.0`
/// - `|value| >= outer` → `±1.0`
/// - Otherwise → `(|value| - inner) / (outer - inner)`, sign preserved
///
/// This implements the DESIGN.md formula: the live range `[inner, outer]`
/// is remapped to `[0.0, 1.0]`.
fn apply_dead_zone_f32(value: f32, inner: f32, outer: f32, signed: bool) -> f32 {
    if inner <= 0.0 && outer >= 1.0 {
        return value;
    }
    let range = outer - inner;
    if range <= 0.0 {
        return 0.0;
    }
    if signed {
        let abs = value.abs();
        if abs < inner {
            0.0
        } else if abs >= outer {
            value.signum()
        } else {
            ((abs - inner) / range) * value.signum()
        }
    } else if value < inner {
        0.0
    } else if value >= outer {
        1.0
    } else {
        (value - inner) / range
    }
}

/// Combined inner + outer radial dead zone for `[f32; 2]`.
///
/// Remaps vector magnitude through `[inner, outer]` → `[0.0, 1.0]`,
/// preserving direction.
fn apply_dead_zone_radial(value: [f32; 2], inner: f32, outer: f32) -> [f32; 2] {
    if inner <= 0.0 && outer >= 1.0 {
        return value;
    }
    let range = outer - inner;
    if range <= 0.0 {
        return [0.0, 0.0];
    }
    let mag = (value[0] * value[0] + value[1] * value[1]).sqrt();
    if mag < inner {
        [0.0, 0.0]
    } else if mag >= outer {
        // Clamp magnitude to 1.0, preserve direction
        let scale = 1.0 / mag;
        [value[0] * scale, value[1] * scale]
    } else {
        let remapped_mag = (mag - inner) / range;
        let scale = remapped_mag / mag;
        [value[0] * scale, value[1] * scale]
    }
}

/// Apply response curve to a value (assumed to be in remapped range).
fn apply_curve(value: f32, curve: AxisCurve) -> f32 {
    match curve {
        AxisCurve::Linear => value,
        AxisCurve::Quadratic => value.abs().powi(2) * value.signum(),
        AxisCurve::Logarithmic => {
            // Map [0,1] -> [0,1] via log10(1 + x*9).
            // More sensitivity at low deflections.
            let abs = value.abs();
            let log_val = (1.0 + abs * 9.0).log10();
            log_val * value.signum()
        }
    }
}

/// Clamp `[f32; 2]` vector length to 1.0.
fn apply_normalize(value: [f32; 2]) -> [f32; 2] {
    let mag_sq = value[0] * value[0] + value[1] * value[1];
    if mag_sq <= 1.0 {
        value
    } else {
        let mag = mag_sq.sqrt();
        [value[0] / mag, value[1] / mag]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 1e-5;

    fn approx_eq(a: f32, b: f32) -> bool {
        (a - b).abs() < EPSILON
    }

    // -- Combined dead zone (inner + outer) --

    #[test]
    fn dead_zone_below_inner_is_zero() {
        assert_eq!(apply_dead_zone_f32(0.05, 0.1, 1.0, false), 0.0);
        assert_eq!(apply_dead_zone_f32(0.05, 0.1, 1.0, true), 0.0);
        assert_eq!(apply_dead_zone_f32(-0.05, 0.1, 1.0, true), 0.0);
    }

    #[test]
    fn dead_zone_remaps_above_inner() {
        // inner=0.1, outer=1.0: (0.55 - 0.1) / (1.0 - 0.1) = 0.45/0.9 = 0.5
        let result = apply_dead_zone_f32(0.55, 0.1, 1.0, false);
        assert!(approx_eq(result, 0.5));
    }

    #[test]
    fn dead_zone_signed_preserves_sign() {
        let pos = apply_dead_zone_f32(0.55, 0.1, 1.0, true);
        let neg = apply_dead_zone_f32(-0.55, 0.1, 1.0, true);
        assert!(approx_eq(pos, 0.5));
        assert!(approx_eq(neg, -0.5));
    }

    #[test]
    fn combined_dead_zone_inner_and_outer() {
        // inner=0.1, outer=0.9: (0.5 - 0.1) / (0.9 - 0.1) = 0.4/0.8 = 0.5
        let result = apply_dead_zone_f32(0.5, 0.1, 0.9, false);
        assert!(approx_eq(result, 0.5));
    }

    #[test]
    fn combined_dead_zone_at_outer_clamps_to_one() {
        assert!(approx_eq(apply_dead_zone_f32(0.9, 0.1, 0.9, false), 1.0));
        assert!(approx_eq(apply_dead_zone_f32(1.0, 0.1, 0.9, false), 1.0));
    }

    #[test]
    fn combined_dead_zone_signed_at_outer() {
        assert!(approx_eq(apply_dead_zone_f32(0.9, 0.1, 0.9, true), 1.0));
        assert!(approx_eq(apply_dead_zone_f32(-0.9, 0.1, 0.9, true), -1.0));
    }

    #[test]
    fn combined_dead_zone_at_inner_is_zero() {
        // Values exactly at inner threshold produce 0.0 (< not <=)
        assert_eq!(apply_dead_zone_f32(0.1, 0.1, 0.9, false), 0.0);
    }

    // -- Radial dead zone --

    #[test]
    fn radial_dead_zone_below_inner() {
        let result = apply_dead_zone_radial([0.05, 0.05], 0.15, 1.0);
        assert_eq!(result, [0.0, 0.0]);
    }

    #[test]
    fn radial_dead_zone_preserves_direction() {
        let result = apply_dead_zone_radial([0.5, 0.0], 0.1, 1.0);
        // mag=0.5, remapped=(0.5-0.1)/0.9 ≈ 0.4444
        assert!(result[0] > 0.0);
        assert!(approx_eq(result[1], 0.0));
    }

    #[test]
    fn radial_dead_zone_with_outer() {
        // inner=0.1, outer=0.9, value=[0.5, 0.0]
        // mag=0.5, remapped=(0.5-0.1)/(0.9-0.1) = 0.4/0.8 = 0.5
        let result = apply_dead_zone_radial([0.5, 0.0], 0.1, 0.9);
        assert!(approx_eq(result[0], 0.5));
        assert!(approx_eq(result[1], 0.0));
    }

    #[test]
    fn radial_dead_zone_at_outer_clamps() {
        // magnitude >= outer → clamp to unit vector
        let result = apply_dead_zone_radial([1.0, 0.0], 0.1, 0.9);
        assert!(approx_eq(result[0], 1.0));
        assert!(approx_eq(result[1], 0.0));
    }

    // -- Curve --

    #[test]
    fn quadratic_curve() {
        assert!(approx_eq(apply_curve(0.5, AxisCurve::Quadratic), 0.25));
        assert!(approx_eq(apply_curve(-0.5, AxisCurve::Quadratic), -0.25));
        assert!(approx_eq(apply_curve(1.0, AxisCurve::Quadratic), 1.0));
    }

    #[test]
    fn logarithmic_curve() {
        assert!(approx_eq(apply_curve(0.0, AxisCurve::Logarithmic), 0.0));
        assert!(approx_eq(apply_curve(1.0, AxisCurve::Logarithmic), 1.0));
        // Logarithmic should be above linear for intermediate values
        let mid = apply_curve(0.5, AxisCurve::Logarithmic);
        assert!(mid > 0.5);
    }

    // -- Normalize --

    #[test]
    fn normalize_within_unit_circle() {
        let v = apply_normalize([0.5, 0.5]);
        assert_eq!(v, [0.5, 0.5]); // magnitude ~0.707 <= 1.0, no change
    }

    #[test]
    fn normalize_clamps_diagonal() {
        let v = apply_normalize([1.0, 1.0]);
        let mag = (v[0] * v[0] + v[1] * v[1]).sqrt();
        assert!(approx_eq(mag, 1.0));
    }
}
