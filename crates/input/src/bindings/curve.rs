#[derive(Debug, Copy, Clone, PartialEq)]
pub enum AxisCurve {
    Linear,
    Quadratic,
    Logarithmic,
}
impl AxisCurve {
    pub(super) fn apply(
        self,
        value: f32,
    ) -> f32 {
        match self {
            Self::Linear => value,
            Self::Quadratic => value.signum() * value.abs().powi(2),
            Self::Logarithmic => value.signum() * (1.0 + 9.0 * value.abs()).ln() / 10.0_f32.ln(),
        }
    }
}
