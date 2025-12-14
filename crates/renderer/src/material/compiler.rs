//! Material compiler for shader generation and GPU resource creation.

use std::collections::HashMap;

use monarch_gpu::{
    traits::ResourceManager,
    types::{
        commands::{BindGroupDesc, Binding},
        rendering::{BufferUsage, CompareOp, ImageFormat, InputRate},
        shaders::{
            BindGroupLayoutDesc, BindingLayout, BindingType, BufferAttributes, BufferBinding,
            DepthTest, GraphicsStateDesc, PipelineDesc, PipelineType, ShaderEntry, ShaderStage,
        },
        BufferDesc, MemoryLocation,
    },
    BindGroupLayout, Buffer, Handle, Shader,
};

use super::{
    compiled::{Material, MaterialModel},
    desc::{
        AnisotropicMaterialDesc, ClearCoatMaterialDesc, ClothMaterialDesc, MaterialDesc,
        MaterialInput, StandardMaterialDesc,
    },
    shaders::{
        ANISOTROPIC_FRAGMENT, ANISOTROPIC_VERTEX, CLEARCOAT_FRAGMENT, CLEARCOAT_VERTEX,
        CLOTH_FRAGMENT, CLOTH_VERTEX, COMMON_GLSL, LIGHT_GLSL, STANDARD_FRAGMENT, STANDARD_VERTEX,
    },
    uniforms::{
        AnisotropicMaterialUniforms, ClearCoatMaterialUniforms, ClothMaterialUniforms,
        StandardMaterialUniforms,
    },
};

use crate::error::MaterialError;

/// Signature for pipeline caching.
///
/// Materials with the same signature share a pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct MaterialSignature {
    /// Which material model.
    model: MaterialModel,
    /// Bitmask of which parameters are textures.
    texture_mask: u32,
    /// Output color format.
    color_format: ImageFormat,
    /// Depth format (if any).
    depth_format: Option<ImageFormat>,
}

/// Texture slot indices for each parameter.
mod texture_slots {
    pub const BASE_COLOR: u32 = 0;
    pub const METALLIC: u32 = 1; // Also SHEEN for cloth
    pub const ROUGHNESS: u32 = 2;
    pub const NORMAL_MAP: u32 = 3;
    pub const EMISSIVE: u32 = 4; // Also SUBSURFACE for cloth
    pub const AO: u32 = 5;
    pub const CLEAR_COAT: u32 = 6; // Also ANISOTROPY
    pub const CLEAR_COAT_NORMAL: u32 = 7; // Also ANISOTROPY_DIRECTION
}

/// Compiles material descriptors into GPU-ready materials.
pub struct MaterialCompiler {
    /// Shaderc compiler instance.
    compiler: shaderc::Compiler,

    /// Cached pipelines by signature.
    pipeline_cache: HashMap<MaterialSignature, Handle<Shader>>,

    /// Cached bind group layouts for uniform buffers (one per model).
    uniform_layouts: HashMap<MaterialModel, Handle<BindGroupLayout>>,

    /// Cached bind group layouts for textures (by texture count).
    texture_layouts: HashMap<u32, Handle<BindGroupLayout>>,
}

impl MaterialCompiler {
    /// Create a new material compiler.
    pub fn new() -> Result<Self, MaterialError> {
        let compiler = shaderc::Compiler::new()
            .ok_or_else(|| MaterialError::ShaderCompilation("Failed to create shaderc compiler".into()))?;

        Ok(Self {
            compiler,
            pipeline_cache: HashMap::new(),
            uniform_layouts: HashMap::new(),
            texture_layouts: HashMap::new(),
        })
    }

    /// Compile a material descriptor into a GPU-ready material.
    ///
    /// The `scene_layout` parameter is the bind group layout for set 2 (scene uniforms
    /// and lights). Pass `None` for custom materials that don't use the standard scene
    /// uniforms.
    pub fn compile<RM: ResourceManager>(
        &mut self,
        desc: &MaterialDesc,
        resource_manager: &mut RM,
        color_format: ImageFormat,
        depth_format: Option<ImageFormat>,
        scene_layout: Option<Handle<BindGroupLayout>>,
    ) -> Result<Material, MaterialError> {
        let model = match desc {
            MaterialDesc::Standard(_) => MaterialModel::Standard,
            MaterialDesc::ClearCoat(_) => MaterialModel::ClearCoat,
            MaterialDesc::Anisotropic(_) => MaterialModel::Anisotropic,
            MaterialDesc::Cloth(_) => MaterialModel::Cloth,
        };

        let texture_mask = self.compute_texture_mask(desc);
        let signature = MaterialSignature {
            model,
            texture_mask,
            color_format,
            depth_format,
        };

        // Get or create bind group layouts
        let uniform_layout = self.get_or_create_uniform_layout(model, resource_manager)?;
        let texture_layout = if texture_mask != 0 {
            Some(self.get_or_create_texture_layout(texture_mask.count_ones(), resource_manager)?)
        } else {
            None
        };

        // Create empty placeholder layout for set 1 when no textures but scene layout exists.
        // This keeps scene uniforms at set 2 where shaders expect them.
        let empty_placeholder_layout = if texture_layout.is_none() && scene_layout.is_some() {
            Some(
                resource_manager
                    .create_bind_group_layout(&BindGroupLayoutDesc::default().bindings(&[]))
                    .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?,
            )
        } else {
            None
        };

        // Get or create pipeline
        let pipeline = self.get_or_create_pipeline(
            signature,
            &uniform_layout,
            texture_layout.as_ref().or(empty_placeholder_layout.as_ref()),
            scene_layout,
            resource_manager,
        )?;

        // Create uniform buffer
        let uniform_buffer = self.create_uniform_buffer(desc, resource_manager)?;

        // Create bind groups
        let uniform_bind_group = resource_manager
            .create_bind_group(
                &BindGroupDesc::new(uniform_layout).bindings(&[Binding::UniformBuffer(uniform_buffer)]),
            )
            .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?;

        let texture_bind_group = if let Some(tex_layout) = texture_layout {
            let bindings = self.collect_texture_bindings(desc);
            if !bindings.is_empty() {
                Some(
                    resource_manager
                        .create_bind_group(&BindGroupDesc::new(tex_layout).bindings(&bindings))
                        .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?,
                )
            } else {
                None
            }
        } else if let Some(empty_layout) = empty_placeholder_layout {
            // Create empty bind group for set 1 placeholder
            Some(
                resource_manager
                    .create_bind_group(&BindGroupDesc::new(empty_layout).bindings(&[]))
                    .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?,
            )
        } else {
            None
        };

        Ok(Material::new(
            pipeline,
            uniform_buffer,
            uniform_bind_group,
            texture_bind_group,
            model,
        ))
    }

    /// Compute a bitmask indicating which parameters use textures.
    fn compute_texture_mask(&self, desc: &MaterialDesc) -> u32 {
        let mut mask = 0u32;

        match desc {
            MaterialDesc::Standard(m) => {
                if m.base_color.is_texture() {
                    mask |= 1 << texture_slots::BASE_COLOR;
                }
                if m.metallic.is_texture() {
                    mask |= 1 << texture_slots::METALLIC;
                }
                if m.roughness.is_texture() {
                    mask |= 1 << texture_slots::ROUGHNESS;
                }
                if m.normal_map.is_some() {
                    mask |= 1 << texture_slots::NORMAL_MAP;
                }
                if m.emissive.is_texture() {
                    mask |= 1 << texture_slots::EMISSIVE;
                }
                if m.ambient_occlusion.is_texture() {
                    mask |= 1 << texture_slots::AO;
                }
            }
            MaterialDesc::ClearCoat(m) => {
                // Include base material textures
                mask = self.compute_texture_mask(&MaterialDesc::Standard(m.base.clone()));
                if m.clear_coat.is_texture() {
                    mask |= 1 << texture_slots::CLEAR_COAT;
                }
                if m.clear_coat_normal.is_some() {
                    mask |= 1 << texture_slots::CLEAR_COAT_NORMAL;
                }
            }
            MaterialDesc::Anisotropic(m) => {
                mask = self.compute_texture_mask(&MaterialDesc::Standard(m.base.clone()));
                if m.anisotropy.is_texture() {
                    mask |= 1 << texture_slots::CLEAR_COAT; // Reusing slot 6
                }
                if m.anisotropy_direction.is_some() {
                    mask |= 1 << texture_slots::CLEAR_COAT_NORMAL; // Reusing slot 7
                }
            }
            MaterialDesc::Cloth(m) => {
                if m.base_color.is_texture() {
                    mask |= 1 << texture_slots::BASE_COLOR;
                }
                if m.sheen_color.is_texture() {
                    mask |= 1 << texture_slots::METALLIC; // Reusing slot 1
                }
                if m.roughness.is_texture() {
                    mask |= 1 << texture_slots::ROUGHNESS;
                }
                if m.normal_map.is_some() {
                    mask |= 1 << texture_slots::NORMAL_MAP;
                }
                if m.subsurface_color.is_texture() {
                    mask |= 1 << texture_slots::EMISSIVE; // Reusing slot 4
                }
                if m.ambient_occlusion.is_texture() {
                    mask |= 1 << texture_slots::AO;
                }
            }
        }

        mask
    }

    /// Get or create the uniform buffer bind group layout for a material model.
    fn get_or_create_uniform_layout<RM: ResourceManager>(
        &mut self,
        model: MaterialModel,
        resource_manager: &mut RM,
    ) -> Result<Handle<BindGroupLayout>, MaterialError> {
        if let Some(&layout) = self.uniform_layouts.get(&model) {
            return Ok(layout);
        }

        let layout = resource_manager
            .create_bind_group_layout(
                &BindGroupLayoutDesc::default().bindings(&[BindingLayout::default()
                    .binding_type(BindingType::UniformBuffer)
                    .count(1)
                    .shader_stage(ShaderStage::Fragment)]),
            )
            .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?;

        self.uniform_layouts.insert(model, layout);
        Ok(layout)
    }

    /// Get or create a texture bind group layout for the given texture count.
    fn get_or_create_texture_layout<RM: ResourceManager>(
        &mut self,
        texture_count: u32,
        resource_manager: &mut RM,
    ) -> Result<Handle<BindGroupLayout>, MaterialError> {
        if let Some(&layout) = self.texture_layouts.get(&texture_count) {
            return Ok(layout);
        }

        let bindings: Vec<BindingLayout> = (0..texture_count)
            .map(|_| {
                BindingLayout::default()
                    .binding_type(BindingType::CombinedImageSampler)
                    .count(1)
                    .shader_stage(ShaderStage::Fragment)
            })
            .collect();

        let layout = resource_manager
            .create_bind_group_layout(&BindGroupLayoutDesc::default().bindings(&bindings))
            .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?;

        self.texture_layouts.insert(texture_count, layout);
        Ok(layout)
    }

    /// Get or create a pipeline for the given signature.
    fn get_or_create_pipeline<RM: ResourceManager>(
        &mut self,
        signature: MaterialSignature,
        uniform_layout: &Handle<BindGroupLayout>,
        texture_layout: Option<&Handle<BindGroupLayout>>,
        scene_layout: Option<Handle<BindGroupLayout>>,
        resource_manager: &mut RM,
    ) -> Result<Handle<Shader>, MaterialError> {
        if let Some(&pipeline) = self.pipeline_cache.get(&signature) {
            return Ok(pipeline);
        }

        // Generate shader source
        let (vert_src, frag_src) = self.generate_shader_source(signature);

        // Compile to SPIR-V
        let vert_spirv = self.compile_glsl(&vert_src, shaderc::ShaderKind::Vertex, "vertex")?;
        let frag_spirv = self.compile_glsl(&frag_src, shaderc::ShaderKind::Fragment, "fragment")?;

        // Build bind group layouts list
        // set 0: material uniforms
        // set 1: material textures (or empty placeholder)
        // set 2: scene uniforms (camera, lights, model)
        let mut layouts = vec![*uniform_layout];
        if let Some(tex_layout) = texture_layout {
            layouts.push(*tex_layout);
        }
        if let Some(scene) = scene_layout {
            layouts.push(scene);
        }

        // Standard material vertex format:
        // location 0: vec3 position (offset 0)
        // location 1: vec3 normal (offset 12)
        // location 2: vec2 uv (offset 24)
        // Total stride: 32 bytes
        // Note: location is determined by index in the attributes array
        let vertex_attributes = [
            BufferAttributes {
                offset: 0,
                format: ImageFormat::R32G32B32Float, // vec3 position
            },
            BufferAttributes {
                offset: 12,
                format: ImageFormat::R32G32B32Float, // vec3 normal
            },
            BufferAttributes {
                offset: 24,
                format: ImageFormat::R32G32Float, // vec2 uv
            },
        ];

        let vertex_binding = BufferBinding {
            stride: 32,
            attributes: &vertex_attributes,
            input_rate: InputRate::Vertex,
        };

        let buffer_bindings = [vertex_binding];
        let color_formats = [signature.color_format];

        let mut graphics_state = GraphicsStateDesc::default()
            .buffer_bindings(&buffer_bindings)
            .color_formats(&color_formats);

        if let Some(depth_fmt) = signature.depth_format {
            graphics_state = graphics_state
                .depth_stencil_format(depth_fmt)
                .depth_test(DepthTest::default().compare(CompareOp::Less).write(true));
        }

        // Create pipeline
        let pipeline = resource_manager
            .create_pipeline(
                &PipelineDesc::default()
                    .debug_name(format!("{:?}_material", signature.model))
                    .pipeline_type(PipelineType::Graphics)
                    .stages(&[
                        ShaderEntry::default()
                            .stage(ShaderStage::Vertex)
                            .byte_code(&vert_spirv),
                        ShaderEntry::default()
                            .stage(ShaderStage::Fragment)
                            .byte_code(&frag_spirv),
                    ])
                    .bind_groups(&layouts)
                    .graphics_state(graphics_state),
            )
            .map_err(|e| MaterialError::PipelineCreation(e.to_string()))?;

        self.pipeline_cache.insert(signature, pipeline);
        Ok(pipeline)
    }

    /// Generate shader source code for the given signature.
    fn generate_shader_source(&self, signature: MaterialSignature) -> (String, String) {
        let (vert_template, frag_template) = match signature.model {
            MaterialModel::Standard => (STANDARD_VERTEX, STANDARD_FRAGMENT),
            MaterialModel::ClearCoat => (CLEARCOAT_VERTEX, CLEARCOAT_FRAGMENT),
            MaterialModel::Anisotropic => (ANISOTROPIC_VERTEX, ANISOTROPIC_FRAGMENT),
            MaterialModel::Cloth => (CLOTH_VERTEX, CLOTH_FRAGMENT),
        };

        let defines = self.generate_defines(signature);

        // Insert common GLSL (BRDF functions) and light GLSL (uniforms + evaluation)
        // into fragment shader at the placeholder location
        let combined_glsl = format!("{}\n{}", COMMON_GLSL, LIGHT_GLSL);
        let frag_src = frag_template.replace("// COMMON_GLSL_PLACEHOLDER", &combined_glsl);
        let frag_src = format!("{}\n{}", defines, frag_src);
        let vert_src = format!("{}\n{}", defines, vert_template);

        (vert_src, frag_src)
    }

    /// Generate #define directives based on texture mask.
    fn generate_defines(&self, signature: MaterialSignature) -> String {
        let mut defines = String::new();

        if signature.texture_mask & (1 << texture_slots::BASE_COLOR) != 0 {
            defines.push_str("#define BASE_COLOR_TEXTURE\n");
        }
        if signature.texture_mask & (1 << texture_slots::METALLIC) != 0 {
            match signature.model {
                MaterialModel::Cloth => defines.push_str("#define SHEEN_TEXTURE\n"),
                _ => defines.push_str("#define METALLIC_TEXTURE\n"),
            }
        }
        if signature.texture_mask & (1 << texture_slots::ROUGHNESS) != 0 {
            defines.push_str("#define ROUGHNESS_TEXTURE\n");
        }
        if signature.texture_mask & (1 << texture_slots::NORMAL_MAP) != 0 {
            defines.push_str("#define NORMAL_MAP\n");
        }
        if signature.texture_mask & (1 << texture_slots::EMISSIVE) != 0 {
            match signature.model {
                MaterialModel::Cloth => defines.push_str("#define SUBSURFACE_TEXTURE\n"),
                _ => defines.push_str("#define EMISSIVE_TEXTURE\n"),
            }
        }
        if signature.texture_mask & (1 << texture_slots::AO) != 0 {
            defines.push_str("#define AO_TEXTURE\n");
        }
        if signature.texture_mask & (1 << texture_slots::CLEAR_COAT) != 0 {
            match signature.model {
                MaterialModel::ClearCoat => defines.push_str("#define CLEAR_COAT_TEXTURE\n"),
                MaterialModel::Anisotropic => defines.push_str("#define ANISOTROPY_TEXTURE\n"),
                _ => {}
            }
        }
        if signature.texture_mask & (1 << texture_slots::CLEAR_COAT_NORMAL) != 0 {
            match signature.model {
                MaterialModel::ClearCoat => defines.push_str("#define CLEAR_COAT_NORMAL_MAP\n"),
                MaterialModel::Anisotropic => defines.push_str("#define ANISOTROPY_DIRECTION_MAP\n"),
                _ => {}
            }
        }

        defines
    }

    /// Compile GLSL source to SPIR-V.
    fn compile_glsl(
        &self,
        source: &str,
        kind: shaderc::ShaderKind,
        name: &str,
    ) -> Result<Vec<u8>, MaterialError> {
        let artifact = self
            .compiler
            .compile_into_spirv(source, kind, name, "main", None)
            .map_err(|e| MaterialError::ShaderCompilation(e.to_string()))?;

        Ok(artifact.as_binary_u8().to_vec())
    }

    /// Create a uniform buffer for the material.
    fn create_uniform_buffer<RM: ResourceManager>(
        &self,
        desc: &MaterialDesc,
        resource_manager: &mut RM,
    ) -> Result<Handle<Buffer>, MaterialError> {
        let (data, size) = match desc {
            MaterialDesc::Standard(m) => {
                let uniforms = self.create_standard_uniforms(m);
                let bytes = unsafe {
                    std::slice::from_raw_parts(
                        &uniforms as *const _ as *const u8,
                        std::mem::size_of::<StandardMaterialUniforms>(),
                    )
                };
                (bytes.to_vec(), std::mem::size_of::<StandardMaterialUniforms>())
            }
            MaterialDesc::ClearCoat(m) => {
                let uniforms = self.create_clearcoat_uniforms(m);
                let bytes = unsafe {
                    std::slice::from_raw_parts(
                        &uniforms as *const _ as *const u8,
                        std::mem::size_of::<ClearCoatMaterialUniforms>(),
                    )
                };
                (bytes.to_vec(), std::mem::size_of::<ClearCoatMaterialUniforms>())
            }
            MaterialDesc::Anisotropic(m) => {
                let uniforms = self.create_anisotropic_uniforms(m);
                let bytes = unsafe {
                    std::slice::from_raw_parts(
                        &uniforms as *const _ as *const u8,
                        std::mem::size_of::<AnisotropicMaterialUniforms>(),
                    )
                };
                (bytes.to_vec(), std::mem::size_of::<AnisotropicMaterialUniforms>())
            }
            MaterialDesc::Cloth(m) => {
                let uniforms = self.create_cloth_uniforms(m);
                let bytes = unsafe {
                    std::slice::from_raw_parts(
                        &uniforms as *const _ as *const u8,
                        std::mem::size_of::<ClothMaterialUniforms>(),
                    )
                };
                (bytes.to_vec(), std::mem::size_of::<ClothMaterialUniforms>())
            }
        };

        let buffer = resource_manager
            .create_buffer(
                &BufferDesc::default()
                    .size(size)
                    .usage(BufferUsage::Uniform)
                    .location(MemoryLocation::CpuToGpu),
            )
            .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?;

        resource_manager
            .copy_slice_to_buffer(buffer, &data)
            .map_err(|e| MaterialError::ResourceCreation(e.to_string()))?;

        Ok(buffer)
    }

    fn create_standard_uniforms(&self, m: &StandardMaterialDesc) -> StandardMaterialUniforms {
        StandardMaterialUniforms {
            base_color: self.extract_value_or_default(&m.base_color, [1.0, 1.0, 1.0, 1.0]),
            metallic: self.extract_scalar_or_default(&m.metallic, 0.0),
            roughness: self.extract_scalar_or_default(&m.roughness, 0.5),
            reflectance: self.extract_scalar_or_default(&m.reflectance, 0.5),
            ambient_occlusion: self.extract_scalar_or_default(&m.ambient_occlusion, 1.0),
            emissive: {
                let e = self.extract_value_or_default(&m.emissive, [0.0, 0.0, 0.0]);
                [e[0], e[1], e[2], 0.0]
            },
        }
    }

    fn create_clearcoat_uniforms(&self, m: &ClearCoatMaterialDesc) -> ClearCoatMaterialUniforms {
        ClearCoatMaterialUniforms {
            base: self.create_standard_uniforms(&m.base),
            clear_coat: self.extract_scalar_or_default(&m.clear_coat, 1.0),
            clear_coat_roughness: self.extract_scalar_or_default(&m.clear_coat_roughness, 0.0),
            _pad: [0.0; 2],
        }
    }

    fn create_anisotropic_uniforms(&self, m: &AnisotropicMaterialDesc) -> AnisotropicMaterialUniforms {
        AnisotropicMaterialUniforms {
            base: self.create_standard_uniforms(&m.base),
            anisotropy: self.extract_scalar_or_default(&m.anisotropy, 0.0),
            _pad: [0.0; 3],
        }
    }

    fn create_cloth_uniforms(&self, m: &ClothMaterialDesc) -> ClothMaterialUniforms {
        ClothMaterialUniforms {
            base_color: self.extract_value_or_default(&m.base_color, [1.0, 1.0, 1.0, 1.0]),
            roughness: self.extract_scalar_or_default(&m.roughness, 0.5),
            ambient_occlusion: self.extract_scalar_or_default(&m.ambient_occlusion, 1.0),
            _pad0: [0.0; 2],
            sheen_color: {
                let s = self.extract_value_or_default(&m.sheen_color, [0.0, 0.0, 0.0]);
                [s[0], s[1], s[2], 0.0]
            },
            subsurface_color: {
                let s = self.extract_value_or_default(&m.subsurface_color, [0.0, 0.0, 0.0]);
                [s[0], s[1], s[2], 0.0]
            },
        }
    }

    fn extract_value_or_default<T: Clone>(&self, input: &MaterialInput<T>, default: T) -> T {
        match input {
            MaterialInput::Value(v) => v.clone(),
            MaterialInput::Texture { .. } => default,
        }
    }

    fn extract_scalar_or_default(&self, input: &MaterialInput<f32>, default: f32) -> f32 {
        match input {
            MaterialInput::Value(v) => *v,
            MaterialInput::Texture { .. } => default,
        }
    }

    /// Collect texture bindings from the material descriptor.
    fn collect_texture_bindings(&self, desc: &MaterialDesc) -> Vec<Binding> {
        let mut bindings = Vec::new();

        match desc {
            MaterialDesc::Standard(m) => {
                self.add_texture_binding(&mut bindings, &m.base_color);
                self.add_texture_binding(&mut bindings, &m.metallic);
                self.add_texture_binding(&mut bindings, &m.roughness);
                if let Some(tex) = m.normal_map {
                    bindings.push(Binding::CombinedImageSampler(tex));
                }
                self.add_texture_binding(&mut bindings, &m.emissive);
                self.add_texture_binding(&mut bindings, &m.ambient_occlusion);
            }
            MaterialDesc::ClearCoat(m) => {
                self.add_texture_binding(&mut bindings, &m.base.base_color);
                self.add_texture_binding(&mut bindings, &m.base.metallic);
                self.add_texture_binding(&mut bindings, &m.base.roughness);
                if let Some(tex) = m.base.normal_map {
                    bindings.push(Binding::CombinedImageSampler(tex));
                }
                self.add_texture_binding(&mut bindings, &m.base.emissive);
                self.add_texture_binding(&mut bindings, &m.base.ambient_occlusion);
                self.add_texture_binding(&mut bindings, &m.clear_coat);
                if let Some(tex) = m.clear_coat_normal {
                    bindings.push(Binding::CombinedImageSampler(tex));
                }
            }
            MaterialDesc::Anisotropic(m) => {
                self.add_texture_binding(&mut bindings, &m.base.base_color);
                self.add_texture_binding(&mut bindings, &m.base.metallic);
                self.add_texture_binding(&mut bindings, &m.base.roughness);
                if let Some(tex) = m.base.normal_map {
                    bindings.push(Binding::CombinedImageSampler(tex));
                }
                self.add_texture_binding(&mut bindings, &m.base.emissive);
                self.add_texture_binding(&mut bindings, &m.base.ambient_occlusion);
                self.add_texture_binding(&mut bindings, &m.anisotropy);
                if let Some(tex) = m.anisotropy_direction {
                    bindings.push(Binding::CombinedImageSampler(tex));
                }
            }
            MaterialDesc::Cloth(m) => {
                self.add_texture_binding(&mut bindings, &m.base_color);
                self.add_texture_binding(&mut bindings, &m.sheen_color);
                self.add_texture_binding(&mut bindings, &m.roughness);
                if let Some(tex) = m.normal_map {
                    bindings.push(Binding::CombinedImageSampler(tex));
                }
                self.add_texture_binding(&mut bindings, &m.subsurface_color);
                self.add_texture_binding(&mut bindings, &m.ambient_occlusion);
            }
        }

        bindings
    }

    fn add_texture_binding<T>(&self, bindings: &mut Vec<Binding>, input: &MaterialInput<T>) {
        if let MaterialInput::Texture { texture, .. } = input {
            bindings.push(Binding::CombinedImageSampler(*texture));
        }
    }
}

impl Default for MaterialCompiler {
    fn default() -> Self {
        Self::new().expect("Failed to create material compiler")
    }
}
