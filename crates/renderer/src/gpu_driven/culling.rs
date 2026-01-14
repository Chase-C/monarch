//! GPU frustum culling pass.
//!
//! Provides compute-based frustum culling that filters draw commands
//! based on bounding sphere visibility tests.

use glam::Vec4;
use monarch_gpu::{
    monarch::{ResourceManager, CommandBuffer},
    types::{self, Handle, ShaderStage, BindingType, BindingLayout, Binding, BufferUsage, MemoryLocation},
};

use super::{IndirectBufferAddresses, IndirectCommandManager, SceneDataGpu};

/// Uniform buffer data for the frustum culling shader.
///
/// This structure matches the std140 layout in the shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrustumCullUniforms {
    /// Frustum planes (xyz = normal, w = distance)
    pub frustum_planes: [[f32; 4]; 6],
    /// Input commands buffer address
    pub input_commands_ptr: u64,
    /// Output commands buffer address
    pub output_commands_ptr: u64,
    /// Count buffer address
    pub count_ptr: u64,
    /// Bounds buffer address
    pub bounds_ptr: u64,
    /// Total number of draws to process
    pub draw_count: u32,
    /// Padding
    pub _pad: [u32; 3],
}

impl Default for FrustumCullUniforms {
    fn default() -> Self {
        Self {
            frustum_planes: [[0.0; 4]; 6],
            input_commands_ptr: 0,
            output_commands_ptr: 0,
            count_ptr: 0,
            bounds_ptr: 0,
            draw_count: 0,
            _pad: [0; 3],
        }
    }
}

impl FrustumCullUniforms {
    /// Create uniforms from scene data and buffer addresses.
    pub fn new(
        scene: &SceneDataGpu,
        addresses: IndirectBufferAddresses,
        draw_count: u32,
    ) -> Self {
        Self {
            frustum_planes: scene.frustum_planes,
            input_commands_ptr: addresses.input_commands,
            output_commands_ptr: addresses.output_commands,
            count_ptr: addresses.count,
            bounds_ptr: addresses.bounds,
            draw_count,
            _pad: [0; 3],
        }
    }

    /// Set frustum planes from glam Vec4 array.
    pub fn set_frustum_planes(&mut self, planes: &[Vec4; 6]) {
        for (i, plane) in planes.iter().enumerate() {
            self.frustum_planes[i] = plane.to_array();
        }
    }
}

/// Frustum culling compute pass.
///
/// Runs a compute shader that tests bounding spheres against frustum planes
/// and outputs surviving draw commands with compaction.
pub struct FrustumCullingPass {
    /// Compute pipeline for culling
    pipeline: Handle<types::Shader>,
    /// Bind group layout for uniforms
    bind_group_layout: Handle<types::BindGroupLayout>,
    /// Uniform buffer (double-buffered)
    uniform_buffers: [Handle<types::Buffer>; 2],
    /// Current frame index
    frame_index: usize,
}

impl FrustumCullingPass {
    /// Frustum culling shader source (GLSL).
    pub const SHADER_SOURCE: &'static str = include_str!("../../shaders/cull_frustum.comp");

    /// Create a new frustum culling pass.
    pub fn new<A: monarch_gpu::Api>(
        resource_manager: &mut A::ResourceManager,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        // Compile shader to SPIR-V
        let compiler = shaderc::Compiler::new()
            .ok_or("Failed to create shaderc compiler")?;
        let spirv = compiler.compile_into_spirv(
            Self::SHADER_SOURCE,
            shaderc::ShaderKind::Compute,
            "cull_frustum.comp",
            "main",
            None,
        )?;

        // Create bind group layout
        let bindings = [BindingLayout {
            binding_type: BindingType::UniformBuffer,
            shader_stage: ShaderStage::Compute,
            count: 1,
        }];
        let bind_group_layout = resource_manager.create_bind_group_layout(&types::BindGroupLayoutDesc {
            bindings: &bindings,
            variable_binding: None,
        })?;

        // Create pipeline
        let stages = [types::ShaderEntry {
            stage: ShaderStage::Compute,
            byte_code: spirv.as_binary_u8(),
            entry_point: "main".to_string(),
        }];

        let bind_groups = [bind_group_layout];

        let pipeline = resource_manager.create_shader(&types::ShaderDesc {
            debug_name: Some("FrustumCulling".into()),
            pipeline_type: types::PipelineType::Compute,
            stages: &stages,
            bind_groups: &bind_groups,
            graphics_state: None,
        })?;

        // Create double-buffered uniform buffers
        let uniform_size = std::mem::size_of::<FrustumCullUniforms>();
        let uniform_buffers = [
            resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some("FrustumCullUniforms[0]".into()),
                size: uniform_size,
                usage: BufferUsage::Uniform | BufferUsage::TransferDst,
                location: MemoryLocation::CpuToGpu,
            })?,
            resource_manager.create_buffer(&types::BufferDesc {
                debug_name: Some("FrustumCullUniforms[1]".into()),
                size: uniform_size,
                usage: BufferUsage::Uniform | BufferUsage::TransferDst,
                location: MemoryLocation::CpuToGpu,
            })?,
        ];

        Ok(Self {
            pipeline,
            bind_group_layout,
            uniform_buffers,
            frame_index: 0,
        })
    }

    /// Update uniforms and get bind group for execution.
    pub fn prepare<A: monarch_gpu::Api>(
        &self,
        resource_manager: &mut A::ResourceManager,
        uniforms: &FrustumCullUniforms,
    ) -> Result<Handle<types::BindGroup>, Box<dyn std::error::Error>> {
        // Upload uniforms to current frame's buffer
        resource_manager.copy_slice_to_buffer(
            self.uniform_buffers[self.frame_index],
            bytemuck::bytes_of(uniforms),
        )?;

        // Create bind group for this frame
        let bindings = [Binding::UniformBuffer(self.uniform_buffers[self.frame_index])];
        let bind_group = resource_manager.create_bind_group(&types::BindGroupDesc {
            layout: self.bind_group_layout,
            bindings: &bindings,
        })?;

        Ok(bind_group)
    }

    /// Execute the culling pass.
    pub fn execute<S: CommandBuffer>(
        &self,
        span: &S,
        bind_group: Handle<types::BindGroup>,
        draw_count: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Calculate workgroup count (64 threads per group)
        let workgroup_count = (draw_count + 63) / 64;

        span.dispatch_compute(types::ComputeDispatchDesc {
            shader: self.pipeline,
            workgroups: [workgroup_count, 1, 1],
            bind_groups: &[bind_group],
        })?;

        Ok(())
    }

    /// Advance to the next frame.
    pub fn advance_frame(&mut self) {
        self.frame_index = (self.frame_index + 1) % 2;
    }

    /// Get the pipeline handle.
    pub fn pipeline(&self) -> Handle<types::Shader> {
        self.pipeline
    }
}

/// Trait for culling passes, allowing extensibility for different culling strategies.
pub trait CullingPass {
    /// Execute the culling pass on the given command manager.
    fn execute_culling<A: monarch_gpu::Api, S: CommandBuffer>(
        &mut self,
        resource_manager: &mut A::ResourceManager,
        span: &S,
        scene: &SceneDataGpu,
        indirect: &IndirectCommandManager,
    ) -> Result<(), Box<dyn std::error::Error>>;
}

impl CullingPass for FrustumCullingPass {
    fn execute_culling<A: monarch_gpu::Api, S: CommandBuffer>(
        &mut self,
        resource_manager: &mut A::ResourceManager,
        span: &S,
        scene: &SceneDataGpu,
        indirect: &IndirectCommandManager,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let uniforms = FrustumCullUniforms::new(
            scene,
            indirect.buffer_addresses(),
            indirect.draw_count(),
        );

        let bind_group = self.prepare::<A>(resource_manager, &uniforms)?;
        self.execute(span, bind_group, indirect.draw_count())?;
        self.advance_frame();

        Ok(())
    }
}

/// Utility functions for frustum plane extraction.
pub mod frustum {
    use glam::{Mat4, Vec4};

    /// Extract frustum planes from a view-projection matrix.
    ///
    /// Returns planes in order: left, right, bottom, top, near, far.
    /// Each plane is normalized and in the form (nx, ny, nz, d) where
    /// the plane equation is: nx*x + ny*y + nz*z + d = 0
    pub fn extract_planes(view_proj: Mat4) -> [Vec4; 6] {
        let m = view_proj;

        // Extract rows
        let row0 = Vec4::new(m.x_axis.x, m.y_axis.x, m.z_axis.x, m.w_axis.x);
        let row1 = Vec4::new(m.x_axis.y, m.y_axis.y, m.z_axis.y, m.w_axis.y);
        let row2 = Vec4::new(m.x_axis.z, m.y_axis.z, m.z_axis.z, m.w_axis.z);
        let row3 = Vec4::new(m.x_axis.w, m.y_axis.w, m.z_axis.w, m.w_axis.w);

        let mut planes = [
            row3 + row0, // Left
            row3 - row0, // Right
            row3 + row1, // Bottom
            row3 - row1, // Top
            row3 + row2, // Near (for Vulkan with depth [0,1])
            row3 - row2, // Far
        ];

        // Normalize planes
        for plane in &mut planes {
            let len = plane.truncate().length();
            if len > 0.0 {
                *plane /= len;
            }
        }

        planes
    }
}
