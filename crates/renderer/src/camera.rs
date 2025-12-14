//! Camera abstraction for rendering.

use glam::{Mat4, Vec3};

/// Camera projection type.
#[derive(Debug, Clone, Copy)]
pub enum CameraProjection {
    /// Perspective projection with vertical FOV.
    Perspective {
        /// Vertical field of view in radians.
        fov_y: f32,
        /// Aspect ratio (width / height).
        aspect_ratio: f32,
        /// Near clipping plane distance.
        near: f32,
        /// Far clipping plane distance.
        far: f32,
    },
    /// Orthographic projection.
    Orthographic {
        /// Left plane.
        left: f32,
        /// Right plane.
        right: f32,
        /// Bottom plane.
        bottom: f32,
        /// Top plane.
        top: f32,
        /// Near clipping plane distance.
        near: f32,
        /// Far clipping plane distance.
        far: f32,
    },
    /// Custom projection matrix.
    Custom(Mat4),
}

/// A camera for rendering.
///
/// Data container that holds projection parameters and view matrix.
/// User computes the view matrix externally (e.g., using `Mat4::look_at_rh`).
///
/// # Example
///
/// ```ignore
/// use monarch_renderer::Camera;
/// use glam::{Mat4, Vec3};
///
/// let mut camera = Camera::perspective(
///     std::f32::consts::FRAC_PI_4,  // 45° FOV
///     16.0 / 9.0,                    // Aspect ratio
///     0.1,                           // Near plane
///     1000.0,                        // Far plane
/// );
///
/// // Set view matrix from look_at
/// let eye = Vec3::new(0.0, 2.0, 5.0);
/// let target = Vec3::ZERO;
/// camera.set_view(Mat4::look_at_rh(eye, target, Vec3::Y));
/// camera.set_position(eye);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// Projection configuration.
    pub projection: CameraProjection,
    /// View matrix (world-to-camera transform).
    pub view: Mat4,
    /// Camera position in world space (used for lighting calculations).
    pub position: Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            projection: CameraProjection::Perspective {
                fov_y: std::f32::consts::FRAC_PI_4,
                aspect_ratio: 16.0 / 9.0,
                near: 0.1,
                far: 1000.0,
            },
            view: Mat4::IDENTITY,
            position: Vec3::ZERO,
        }
    }
}

impl Camera {
    /// Create a perspective camera.
    ///
    /// # Arguments
    ///
    /// * `fov_y` - Vertical field of view in radians
    /// * `aspect_ratio` - Width / height
    /// * `near` - Near clipping plane distance (must be > 0)
    /// * `far` - Far clipping plane distance (must be > near)
    pub fn perspective(fov_y: f32, aspect_ratio: f32, near: f32, far: f32) -> Self {
        Self {
            projection: CameraProjection::Perspective {
                fov_y,
                aspect_ratio,
                near,
                far,
            },
            view: Mat4::IDENTITY,
            position: Vec3::ZERO,
        }
    }

    /// Create an orthographic camera.
    ///
    /// # Arguments
    ///
    /// * `left` - Left plane coordinate
    /// * `right` - Right plane coordinate
    /// * `bottom` - Bottom plane coordinate
    /// * `top` - Top plane coordinate
    /// * `near` - Near clipping plane distance
    /// * `far` - Far clipping plane distance
    pub fn orthographic(
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    ) -> Self {
        Self {
            projection: CameraProjection::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            },
            view: Mat4::IDENTITY,
            position: Vec3::ZERO,
        }
    }

    /// Create a camera with a custom projection matrix.
    pub fn custom(projection: Mat4) -> Self {
        Self {
            projection: CameraProjection::Custom(projection),
            view: Mat4::IDENTITY,
            position: Vec3::ZERO,
        }
    }

    /// Compute the projection matrix.
    pub fn projection_matrix(&self) -> Mat4 {
        match self.projection {
            CameraProjection::Perspective {
                fov_y,
                aspect_ratio,
                near,
                far,
            } => Mat4::perspective_rh(fov_y, aspect_ratio, near, far),
            CameraProjection::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            } => Mat4::orthographic_rh(left, right, bottom, top, near, far),
            CameraProjection::Custom(m) => m,
        }
    }

    /// Compute the combined view-projection matrix.
    pub fn view_projection(&self) -> Mat4 {
        self.projection_matrix() * self.view
    }

    /// Set the view matrix (chainable).
    pub fn with_view(mut self, view: Mat4) -> Self {
        self.view = view;
        self
    }

    /// Set the camera position (chainable).
    pub fn with_position(mut self, position: Vec3) -> Self {
        self.position = position;
        self
    }

    /// Set the view matrix.
    pub fn set_view(&mut self, view: Mat4) {
        self.view = view;
    }

    /// Set the camera position in world space.
    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }

    /// Update the aspect ratio (for perspective projection).
    ///
    /// No-op if the projection is not perspective.
    pub fn set_aspect_ratio(&mut self, aspect_ratio: f32) {
        if let CameraProjection::Perspective {
            aspect_ratio: ref mut ar,
            ..
        } = self.projection
        {
            *ar = aspect_ratio;
        }
    }

    /// Update the vertical FOV (for perspective projection).
    ///
    /// No-op if the projection is not perspective.
    pub fn set_fov_y(&mut self, fov_y: f32) {
        if let CameraProjection::Perspective {
            fov_y: ref mut fov, ..
        } = self.projection
        {
            *fov = fov_y;
        }
    }

    /// Get the near plane distance.
    pub fn near(&self) -> f32 {
        match self.projection {
            CameraProjection::Perspective { near, .. } => near,
            CameraProjection::Orthographic { near, .. } => near,
            CameraProjection::Custom(_) => 0.0,
        }
    }

    /// Get the far plane distance.
    pub fn far(&self) -> f32 {
        match self.projection {
            CameraProjection::Perspective { far, .. } => far,
            CameraProjection::Orthographic { far, .. } => far,
            CameraProjection::Custom(_) => 1.0,
        }
    }
}
