//! GPU-driven rendering data structures.
//!
//! These types are designed to be sent to the GPU for bindless/indirect rendering.
//! All structures use `#[repr(C)]` for predictable memory layout.

use glam::{Mat4, Vec4};

/// Per-draw instance data for GPU culling and rendering.
///
/// Stored in a GPU buffer, indexed by `first_instance` from indirect commands.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DrawData {
    /// Index into the transform buffer (model matrix)
    pub transform_index: u32,
    /// Index into the material buffer
    pub material_index: u32,
    /// Mesh identifier (could be LOD group or mesh handle)
    pub mesh_id: u32,
    /// Padding for 16-byte alignment
    pub _pad: u32,
}

/// Scene-wide GPU data passed to shaders.
///
/// Contains camera matrices, frustum planes, and BDA pointers to per-frame buffers.
/// Uses raw f32 arrays for bytemuck compatibility.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SceneDataGpu {
    /// Combined view-projection matrix (column-major)
    pub view_proj: [[f32; 4]; 4],
    /// Inverse view-projection matrix (column-major)
    pub view_proj_inverse: [[f32; 4]; 4],
    /// Camera world position (xyz) + near plane (w)
    pub camera_position: [f32; 4],
    /// Camera direction (xyz) + far plane (w)
    pub camera_direction: [f32; 4],
    /// Frustum planes for culling (left, right, bottom, top, near, far)
    /// Each plane: xyz = normal, w = distance
    pub frustum_planes: [[f32; 4]; 6],

    /// Buffer device address: DrawData array
    pub draw_data_ptr: u64,
    /// Buffer device address: Transform (Mat4) array
    pub transform_ptr: u64,
    /// Buffer device address: Material (MaterialGpu) array
    pub material_ptr: u64,
    /// Buffer device address: Bounding sphere array [Vec4: xyz = center, w = radius]
    pub bounds_ptr: u64,

    /// Number of draw calls to process
    pub draw_count: u32,
    /// Current frame index (for temporal effects)
    pub frame_index: u32,
    /// Padding
    pub _pad: [u32; 2],
}

impl Default for SceneDataGpu {
    fn default() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            view_proj_inverse: Mat4::IDENTITY.to_cols_array_2d(),
            camera_position: [0.0, 0.0, 0.0, 0.0],
            camera_direction: [0.0, 0.0, 1.0, 0.0],
            frustum_planes: [[0.0; 4]; 6],
            draw_data_ptr: 0,
            transform_ptr: 0,
            material_ptr: 0,
            bounds_ptr: 0,
            draw_count: 0,
            frame_index: 0,
            _pad: [0; 2],
        }
    }
}

impl SceneDataGpu {
    /// Set the view-projection matrix from a glam Mat4.
    pub fn set_view_proj(&mut self, m: Mat4) {
        self.view_proj = m.to_cols_array_2d();
    }

    /// Set the inverse view-projection matrix from a glam Mat4.
    pub fn set_view_proj_inverse(&mut self, m: Mat4) {
        self.view_proj_inverse = m.to_cols_array_2d();
    }

    /// Set the camera position from a glam Vec4.
    pub fn set_camera_position(&mut self, v: Vec4) {
        self.camera_position = v.to_array();
    }

    /// Set the camera direction from a glam Vec4.
    pub fn set_camera_direction(&mut self, v: Vec4) {
        self.camera_direction = v.to_array();
    }

    /// Set a frustum plane from a glam Vec4.
    pub fn set_frustum_plane(&mut self, index: usize, plane: Vec4) {
        if index < 6 {
            self.frustum_planes[index] = plane.to_array();
        }
    }
}

/// Vulkan-compatible draw indexed indirect command.
///
/// Matches `VkDrawIndexedIndirectCommand` exactly for use with
/// `vkCmdDrawIndexedIndirect` and `vkCmdDrawIndexedIndirectCount`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DrawIndexedIndirectCommand {
    /// Number of indices to draw
    pub index_count: u32,
    /// Number of instances to draw
    pub instance_count: u32,
    /// Offset into the index buffer
    pub first_index: u32,
    /// Value added to vertex index before indexing into vertex buffer
    pub vertex_offset: i32,
    /// First instance ID (indexes into DrawData via gl_InstanceIndex)
    pub first_instance: u32,
}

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
    pub fn new(center: [f32; 3], radius: f32) -> Self {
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
        assert!(positions.len() % 3 == 0, "Position slice length must be divisible by 3");

        let positions: Vec<[f32; 3]> = positions
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect();

        Self::from_positions(&positions)
    }
}

/// GPU material data for bindless rendering.
///
/// Compact representation of material properties that can be indexed in shaders.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MaterialGpu {
    /// Base color (RGBA, premultiplied alpha)
    pub base_color: [f32; 4],
    /// Emissive color (RGB) + emissive strength (A)
    pub emissive: [f32; 4],

    /// Metallic factor [0, 1]
    pub metallic: f32,
    /// Roughness factor [0, 1]
    pub roughness: f32,
    /// Reflectance at normal incidence for dielectrics [0, 1]
    pub reflectance: f32,
    /// Ambient occlusion factor [0, 1]
    pub ambient_occlusion: f32,

    /// Albedo/base color texture index (bindless), 0 = no texture
    pub albedo_tex: u32,
    /// Normal map texture index (bindless), 0 = no texture
    pub normal_tex: u32,
    /// Metallic-roughness texture index (bindless), 0 = no texture
    /// G = roughness, B = metallic
    pub metallic_roughness_tex: u32,
    /// Ambient occlusion texture index (bindless), 0 = no texture
    pub ao_tex: u32,

    /// Emissive texture index (bindless), 0 = no texture
    pub emissive_tex: u32,
    /// Material flags (alpha mode, double-sided, etc.)
    pub flags: u32,
    /// Padding
    pub _pad: [u32; 2],
}

impl Default for MaterialGpu {
    fn default() -> Self {
        Self {
            base_color: [1.0, 1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0, 0.0],
            metallic: 0.0,
            roughness: 0.5,
            reflectance: 0.5,
            ambient_occlusion: 1.0,
            albedo_tex: 0,
            normal_tex: 0,
            metallic_roughness_tex: 0,
            ao_tex: 0,
            emissive_tex: 0,
            flags: 0,
            _pad: [0; 2],
        }
    }
}

/// Material flags for GPU rendering.
pub mod material_flags {
    /// Alpha mode: opaque (no alpha)
    pub const ALPHA_MODE_OPAQUE: u32 = 0;
    /// Alpha mode: alpha test/cutout
    pub const ALPHA_MODE_MASK: u32 = 1;
    /// Alpha mode: alpha blend
    pub const ALPHA_MODE_BLEND: u32 = 2;
    /// Double-sided rendering
    pub const DOUBLE_SIDED: u32 = 1 << 4;
    /// Unlit material (no lighting calculations)
    pub const UNLIT: u32 = 1 << 5;
}
