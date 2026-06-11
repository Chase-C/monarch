//! Bounding sphere for frustum culling.

use glam::Vec4;

/// Bounding sphere for frustum culling.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BoundingSphere {
    /// Center position
    pub center: [f32; 3],
    /// Radius
    pub radius: f32,
}

impl BoundingSphere {
    /// Create a new bounding sphere.
    pub fn new(
        center: [f32; 3],
        radius: f32,
    ) -> Self {
        Self { center, radius }
    }

    /// Create from a Vec4 (xyz = center, w = radius).
    pub fn from_vec4(v: Vec4) -> Self {
        Self {
            center: [v.x, v.y, v.z],
            radius: v.w,
        }
    }

    /// Convert to Vec4 (xyz = center, w = radius).
    pub fn to_vec4(&self) -> Vec4 {
        Vec4::new(self.center[0], self.center[1], self.center[2], self.radius)
    }

    /// Compute a bounding sphere from a set of 3D positions.
    ///
    /// Uses a simple two-pass algorithm: first computes the centroid (center),
    /// then finds the maximum distance from the center (radius).
    pub fn from_positions(positions: &[[f32; 3]]) -> Self {
        if positions.is_empty() {
            return Self::default();
        }

        // Compute centroid
        let mut sum = [0.0f32; 3];
        for pos in positions {
            sum[0] += pos[0];
            sum[1] += pos[1];
            sum[2] += pos[2];
        }
        let count = positions.len() as f32;
        let center = [sum[0] / count, sum[1] / count, sum[2] / count];

        // Compute max distance from center
        let mut max_dist_sq = 0.0f32;
        for pos in positions {
            let dx = pos[0] - center[0];
            let dy = pos[1] - center[1];
            let dz = pos[2] - center[2];
            let dist_sq = dx * dx + dy * dy + dz * dz;
            max_dist_sq = max_dist_sq.max(dist_sq);
        }

        Self {
            center,
            radius: max_dist_sq.sqrt(),
        }
    }

    /// Compute a bounding sphere from positions given as a flat slice of floats.
    ///
    /// The slice must have a length divisible by 3 (xyz triplets).
    pub fn from_positions_flat(positions: &[f32]) -> Self {
        assert!(
            positions.len().is_multiple_of(3),
            "Position slice length must be divisible by 3"
        );

        let positions: Vec<[f32; 3]> = positions.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();

        Self::from_positions(&positions)
    }
}
