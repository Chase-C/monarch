# Task: Unified Material System

**Task ID**: MATERIALS-001  
**Priority**: Medium  
**Category**: Advanced Graphics  
**Estimated Effort**: 4-5 weeks  
**Dependencies**: Automatic Resource Management (recommended)  

## Executive Summary

Implement a comprehensive material system for monarch-gpu that provides physically-based rendering (PBR) materials, shader generation, parameter management, and asset pipeline integration. This creates a high-level abstraction for surface appearance that dramatically simplifies content creation while enabling advanced rendering techniques.

## Problem Statement

### Current Limitations
- **No Material Abstraction**: Developers work directly with shaders and textures
- **Manual Shader Management**: Each material requires custom shader creation
- **No PBR Support**: Missing physically-based rendering foundation
- **Parameter Complexity**: Material parameters scattered across resources
- **Asset Pipeline Gaps**: No standard material format or loading

### Developer Pain Points
- Creating materials requires deep shader programming knowledge
- PBR implementation requires extensive graphics programming
- Material variations need separate shader compilation
- No reusable material building blocks
- Texture management is manual and error-prone

### Impact
- **Development Time**: Material creation takes days instead of minutes
- **Code Duplication**: Similar materials reimplemented repeatedly
- **Visual Consistency**: No standard lighting and shading models
- **Asset Workflow**: Artists cannot iterate on materials efficiently

## Technical Requirements

### Functional Requirements

**1. PBR Material Foundation**
```rust
// Target API for physically-based materials
let metal_material = PBRMaterial::new("brushed_steel")
    .albedo(Color::rgb(0.7, 0.7, 0.8))
    .metallic(0.9)
    .roughness(0.3)
    .normal_map(texture_loader.load("brushed_steel_normal.png")?)
    .roughness_map(texture_loader.load("brushed_steel_roughness.png")?)
    .build(&resource_manager)?;

let fabric_material = PBRMaterial::new("red_velvet")
    .albedo_map(texture_loader.load("red_velvet_albedo.jpg")?)
    .metallic(0.0)
    .roughness(0.8)
    .normal_map(texture_loader.load("red_velvet_normal.jpg")?)
    .subsurface_scattering(SubsurfaceParams {
        color: Color::rgb(0.8, 0.2, 0.2),
        thickness: 0.1,
        translucency: 0.3,
    })
    .build(&resource_manager)?;

// Automatic shader generation based on material features
let material_shader = metal_material.create_shader(&shader_generator)?;
```

**2. Material Parameter System**
```rust
// Dynamic material parameter management
#[derive(Debug, Clone, MaterialParams)]
pub struct PBRParams {
    #[material(color, default = "white")]
    pub albedo: Color,
    
    #[material(texture, optional)]
    pub albedo_map: Option<Handle<Texture>>,
    
    #[material(scalar, range = "0.0..=1.0", default = "0.0")]
    pub metallic: f32,
    
    #[material(texture, optional)]
    pub metallic_map: Option<Handle<Texture>>,
    
    #[material(scalar, range = "0.0..=1.0", default = "0.5")]
    pub roughness: f32,
    
    #[material(texture, optional)]
    pub roughness_map: Option<Handle<Texture>>,
    
    #[material(texture, optional, format = "normal")]
    pub normal_map: Option<Handle<Texture>>,
    
    #[material(scalar, range = "0.0..=1.0", default = "0.0")]
    pub emission_strength: f32,
    
    #[material(color, default = "black")]
    pub emission_color: Color,
    
    #[material(texture, optional)]
    pub emission_map: Option<Handle<Texture>>,
}

// Runtime parameter modification
material.set_parameter("roughness", 0.2)?;
material.set_parameter("emission_strength", 1.5)?;
let current_metallic: f32 = material.get_parameter("metallic")?;
```

**3. Shader Generation System**
```rust
// Automatic shader generation based on material configuration
pub struct MaterialShaderGenerator {
    /// Shader template library
    template_library: ShaderTemplateLibrary,
    /// Feature flag system
    feature_resolver: FeatureResolver,
    /// Shader cache for generated variants
    shader_cache: HashMap<MaterialSignature, Handle<Shader>>,
}

impl MaterialShaderGenerator {
    /// Generate shader for material configuration
    pub fn generate_shader(
        &mut self,
        material: &Material,
        render_context: &RenderContext,
    ) -> Result<Handle<Shader>, Error> {
        let signature = material.get_signature();
        
        // Check cache first
        if let Some(&cached_shader) = self.shader_cache.get(&signature) {
            return Ok(cached_shader);
        }
        
        // Generate new shader variant
        let features = self.extract_material_features(material);
        let shader_source = self.template_library.generate_shader(&features)?;
        
        let shader = self.compile_material_shader(shader_source, material)?;
        self.shader_cache.insert(signature, shader);
        
        Ok(shader)
    }
    
    /// Extract active features from material
    fn extract_material_features(&self, material: &Material) -> MaterialFeatures {
        let mut features = MaterialFeatures::new();
        
        // Texture features
        if material.has_albedo_map() { features.enable(Feature::AlbedoMap); }
        if material.has_normal_map() { features.enable(Feature::NormalMapping); }
        if material.has_metallic_map() { features.enable(Feature::MetallicMap); }
        if material.has_roughness_map() { features.enable(Feature::RoughnessMap); }
        if material.has_emission_map() { features.enable(Feature::EmissionMap); }
        
        // Shading features
        if material.is_transparent() { features.enable(Feature::AlphaBlending); }
        if material.has_subsurface() { features.enable(Feature::SubsurfaceScattering); }
        if material.is_two_sided() { features.enable(Feature::DoubleSided); }
        
        // Lighting features
        features.enable(Feature::PBRLighting);
        if render_context.has_ibl() { features.enable(Feature::ImageBasedLighting); }
        if render_context.has_shadows() { features.enable(Feature::ShadowMapping); }
        
        features
    }
}
```

**4. Material Asset Pipeline**
```rust
// Material loading from standard formats
let material_loader = MaterialLoader::new()
    .register_format(MaterialFormat::GLTF)
    .register_format(MaterialFormat::OBJ_MTL)
    .register_format(MaterialFormat::MonarchMaterial)
    .with_texture_loader(texture_loader);

// Load material from file
let materials = material_loader.load_materials("assets/models/scene.gltf")?;
let wood_material = materials.get("Wood_Floor").unwrap();

// Serialize/deserialize materials
let material_json = serde_json::to_string(&wood_material)?;
let restored_material: PBRMaterial = serde_json::from_str(&material_json)?;

// Hot-reloading support
material_loader.enable_hot_reload(|material_path, updated_material| {
    // Automatically update all instances using this material
    scene.update_material(material_path, updated_material);
})?;
```

### Technical Architecture

**1. Core Material Types**
```rust
/// Base material trait
pub trait Material: Send + Sync {
    /// Get material parameters for binding
    fn get_parameters(&self) -> &dyn MaterialParameters;
    
    /// Get mutable material parameters
    fn get_parameters_mut(&mut self) -> &mut dyn MaterialParameters;
    
    /// Get material signature for shader generation
    fn get_signature(&self) -> MaterialSignature;
    
    /// Create appropriate shader for this material
    fn create_shader(&self, generator: &MaterialShaderGenerator) -> Result<Handle<Shader>, Error>;
    
    /// Get required bind group layout
    fn get_bind_group_layout(&self) -> Handle<BindGroupLayout>;
    
    /// Create bind group with current parameter values
    fn create_bind_group(&self, resource_manager: &ResourceManager) -> Result<Handle<BindGroup>, Error>;
    
    /// Update bind group with current parameters
    fn update_bind_group(&self, bind_group: Handle<BindGroup>, resource_manager: &ResourceManager) -> Result<(), Error>;
}

/// Physically-based rendering material
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PBRMaterial {
    /// Material name for identification
    pub name: String,
    /// PBR parameters
    pub parameters: PBRParams,
    /// Material features and flags
    pub features: MaterialFeatures,
    /// Shader cache
    #[serde(skip)]
    cached_shader: Option<Handle<Shader>>,
    #[serde(skip)]
    cached_bind_group: Option<Handle<BindGroup>>,
}

impl Material for PBRMaterial {
    fn get_signature(&self) -> MaterialSignature {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        
        // Hash material features
        self.features.hash(&mut hasher);
        
        // Hash parameter types (not values)
        if self.parameters.albedo_map.is_some() {
            "albedo_map".hash(&mut hasher);
        }
        if self.parameters.normal_map.is_some() {
            "normal_map".hash(&mut hasher);
        }
        // ... other texture presence
        
        MaterialSignature(hasher.finish())
    }
    
    fn create_shader(&self, generator: &MaterialShaderGenerator) -> Result<Handle<Shader>, Error> {
        generator.generate_shader(self, &RenderContext::current())
    }
}
```

**2. Parameter System**
```rust
/// Material parameter trait for type-safe parameter access
pub trait MaterialParameters {
    /// Get parameter by name
    fn get_parameter(&self, name: &str) -> Result<ParameterValue, Error>;
    
    /// Set parameter by name
    fn set_parameter(&mut self, name: &str, value: ParameterValue) -> Result<(), Error>;
    
    /// Get all parameter names
    fn parameter_names(&self) -> Vec<&str>;
    
    /// Get parameter metadata
    fn parameter_info(&self, name: &str) -> Option<ParameterInfo>;
    
    /// Serialize parameters to uniform buffer data
    fn to_uniform_data(&self) -> Vec<u8>;
}

/// Material parameter value types
#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    Float(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Color(Color),
    Texture(Handle<Texture>),
    Bool(bool),
    Int(i32),
}

/// Parameter metadata for UI generation
#[derive(Debug, Clone)]
pub struct ParameterInfo {
    pub name: String,
    pub display_name: String,
    pub parameter_type: ParameterType,
    pub default_value: ParameterValue,
    pub range: Option<(ParameterValue, ParameterValue)>,
    pub description: String,
    pub ui_hints: UIHints,
}

/// Derive macro for automatic MaterialParameters implementation
#[derive(MaterialParams)]
pub struct CustomMaterialParams {
    #[material(scalar, range = "0.0..=2.0", default = "1.0")]
    pub intensity: f32,
    
    #[material(color, default = "red")]
    pub tint: Color,
    
    #[material(texture, optional)]
    pub pattern_map: Option<Handle<Texture>>,
}
```

**3. Shader Template System**
```rust
/// Shader template library for material generation
pub struct ShaderTemplateLibrary {
    /// Base shader templates
    templates: HashMap<ShaderStage, String>,
    /// Feature-specific code snippets
    features: HashMap<Feature, FeatureCode>,
    /// Include library for common functions
    includes: HashMap<String, String>,
}

impl ShaderTemplateLibrary {
    /// Generate complete shader source
    pub fn generate_shader(&self, features: &MaterialFeatures) -> Result<ShaderSource, Error> {
        let mut vertex_source = self.templates["vertex"].clone();
        let mut fragment_source = self.templates["fragment"].clone();
        
        // Inject feature code
        for feature in features.enabled_features() {
            if let Some(feature_code) = self.features.get(&feature) {
                vertex_source = self.inject_feature_code(&vertex_source, feature_code)?;
                fragment_source = self.inject_feature_code(&fragment_source, feature_code)?;
            }
        }
        
        // Resolve includes
        vertex_source = self.resolve_includes(&vertex_source)?;
        fragment_source = self.resolve_includes(&fragment_source)?;
        
        Ok(ShaderSource {
            vertex: vertex_source,
            fragment: fragment_source,
        })
    }
}

/// Feature-specific shader code
#[derive(Debug, Clone)]
pub struct FeatureCode {
    /// Vertex shader additions
    pub vertex_code: Option<String>,
    /// Fragment shader additions
    pub fragment_code: Option<String>,
    /// Additional uniforms
    pub uniforms: Vec<UniformDefinition>,
    /// Additional textures
    pub textures: Vec<TextureBinding>,
}

/// Material features that affect shader generation
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MaterialFeatures: u64 {
        // Texture features
        const AlbedoMap = 1 << 0;
        const NormalMap = 1 << 1;
        const MetallicMap = 1 << 2;
        const RoughnessMap = 1 << 3;
        const EmissionMap = 1 << 4;
        const OcclusionMap = 1 << 5;
        
        // Shading features
        const PBRLighting = 1 << 10;
        const AlphaBlending = 1 << 11;
        const AlphaTesting = 1 << 12;
        const SubsurfaceScattering = 1 << 13;
        const DoubleSided = 1 << 14;
        
        // Lighting features
        const ShadowMapping = 1 << 20;
        const ImageBasedLighting = 1 << 21;
        const VolumetricLighting = 1 << 22;
        
        // Advanced features
        const Parallax = 1 << 30;
        const DetailMaps = 1 << 31;
        const VertexColors = 1 << 32;
    }
}
```

**4. Material Rendering Integration**
```rust
/// Material-aware rendering
impl PassRenderer {
    /// Draw with material (automatic shader and binding)
    pub fn draw_with_material(
        &self,
        material: &dyn Material,
        mesh: &Mesh,
        transform: &Transform,
    ) -> Result<(), Error> {
        // Get or generate material shader
        let shader = material.get_cached_shader().unwrap_or_else(|| {
            self.shader_generator.generate_shader(material, &self.render_context).unwrap()
        });
        
        // Get or create material bind group
        let material_bind_group = material.get_cached_bind_group().unwrap_or_else(|| {
            material.create_bind_group(&self.resource_manager).unwrap()
        });
        
        // Create transform bind group
        let transform_bind_group = self.create_transform_bind_group(transform)?;
        
        // Render with material
        self.draw(&DrawDesc::Graphics {
            shader,
            triangles: mesh.triangle_count(),
            vertex_buffer: Some(mesh.vertex_buffer()),
            index_buffer: mesh.index_buffer(),
            bind_groups: vec![transform_bind_group, material_bind_group],
            // ... other fields
        })
    }
}
```

## Implementation Plan

### Phase 1: Core Material System (Week 1-2)

**1. Material Framework**
- Define `Material` trait and base types
- Implement `PBRMaterial` with standard parameters
- Create parameter system with type safety
- Add material signature for shader caching

**2. Parameter Management**
- Implement `MaterialParameters` trait
- Create parameter value types and validation
- Add parameter metadata system
- Implement derive macro for custom parameters

**3. Basic PBR Implementation**
- Standard PBR parameter set
- Material builder pattern
- Parameter get/set functionality
- Uniform buffer serialization

### Phase 2: Shader Generation (Week 2-3)

**1. Template System**
- Shader template library
- Feature-based code injection
- Include system for common functions
- Template compilation and validation

**2. Feature System**
- Material feature flags
- Feature code definitions
- Conditional compilation
- Feature dependency resolution

**3. Shader Generation**
- Material signature calculation
- Shader variant generation
- Compilation and caching
- Error handling and debugging

### Phase 3: Asset Pipeline Integration (Week 3-4)

**1. Material Serialization**
- JSON/YAML material format
- Serde integration for materials
- Texture path resolution
- Material versioning

**2. Asset Loading**
- GLTF material import
- OBJ/MTL material support
- Custom material format
- Texture loading integration

**3. Hot Reloading**
- File system watching
- Material update propagation
- Shader recompilation
- Live material editing

### Phase 4: Advanced Features & Polish (Week 4-5)

**1. Advanced Material Types**
- Transparent materials with sorting
- Subsurface scattering materials
- Emissive materials for HDR
- Custom material shaders

**2. Rendering Integration**
- Material-aware draw commands
- Automatic resource binding
- Material sorting and batching
- Performance optimization

**3. Examples and Documentation**
- PBR material examples
- Custom material creation guide
- Asset pipeline documentation
- Performance best practices

## Testing Strategy

### Unit Tests
```rust
#[test]
fn test_pbr_material_creation() {
    let material = PBRMaterial::new("test_material")
        .albedo(Color::rgb(0.8, 0.3, 0.2))
        .metallic(0.0)
        .roughness(0.7)
        .build(&resource_manager)
        .unwrap();
    
    assert_eq!(material.name, "test_material");
    assert_eq!(material.parameters.metallic, 0.0);
}

#[test]
fn test_material_parameter_access() {
    let mut material = create_test_material();
    
    material.set_parameter("roughness", ParameterValue::Float(0.3)).unwrap();
    let roughness: f32 = material.get_parameter("roughness").unwrap().try_into().unwrap();
    
    assert_eq!(roughness, 0.3);
}

#[test]
fn test_shader_generation() {
    let material = PBRMaterial::new("shader_test")
        .albedo_map(test_texture)
        .normal_map(test_normal)
        .build(&resource_manager)
        .unwrap();
    
    let shader = shader_generator.generate_shader(&material, &render_context).unwrap();
    assert!(shader.is_valid());
    
    // Should generate shader with albedo map and normal map features
    let features = material.get_signature().features();
    assert!(features.contains(MaterialFeatures::AlbedoMap));
    assert!(features.contains(MaterialFeatures::NormalMap));
}
```

### Integration Tests
```rust
#[test]
fn test_material_rendering() {
    let material = create_pbr_material();
    let mesh = create_test_mesh();
    let transform = Transform::identity();
    
    let frame = dispatcher.begin_frame(frame_desc)?;
    let pass = frame.begin_rendering(pass_desc)?;
    
    pass.draw_with_material(&material, &mesh, &transform)?;
    
    frame.end_rendering(pass)?;
    frame.submit()?;
    
    // Verify material was rendered correctly
}

#[test]
fn test_material_hot_reload() {
    let material_path = "test_material.json";
    let material = material_loader.load(material_path)?;
    
    // Modify material file
    modify_material_file(material_path, |data| {
        data["roughness"] = 0.9;
    })?;
    
    // Should trigger hot reload
    std::thread::sleep(Duration::from_millis(100));
    
    let reloaded_material = material_loader.get_material(material_path)?;
    assert_eq!(reloaded_material.get_parameter("roughness")?, 0.9);
}
```

### Visual Validation
- PBR material reference comparisons
- Shader generation correctness tests
- Material parameter UI validation
- Asset pipeline integration tests

## Success Criteria

### Functional Success
- [ ] PBR materials render with physically accurate shading
- [ ] Shader generation produces correct variants
- [ ] Material parameters update in real-time
- [ ] Asset loading works for standard formats
- [ ] Hot reloading updates materials instantly

### Performance Success
- [ ] Shader generation overhead <10ms per material
- [ ] Material parameter updates <1ms
- [ ] Asset loading time comparable to manual implementation
- [ ] Render performance within 5% of manual shaders

### Developer Experience Success
- [ ] Material creation takes <5 minutes vs hours manually
- [ ] Parameter system prevents common mistakes
- [ ] Asset pipeline integrates with standard tools
- [ ] Documentation enables rapid material authoring

### Integration Success
- [ ] Works seamlessly with existing rendering systems
- [ ] Compatible with automatic resource management
- [ ] Integrates with render graph system
- [ ] Examples demonstrate clear productivity gains

## Risk Assessment

### Technical Risks
- **Medium**: Shader generation complexity and correctness
- **Low**: Parameter system type safety
- **Medium**: Asset pipeline integration complexity
- **Low**: Performance impact of abstraction

### API Design Risks
- **Medium**: Balancing flexibility with ease of use
- **Low**: Parameter system extensibility
- **Medium**: Material feature system complexity

### Mitigation Strategies
- Start with simple PBR materials and expand gradually
- Extensive visual testing against reference implementations
- Performance benchmarking throughout development
- Reference existing material systems for best practices
- Conservative feature addition with thorough testing

## Dependencies

### Upstream Dependencies
- **Recommended**: Automatic Resource Management for bind group handling
- **Optional**: Render Graph System for advanced material techniques

### Downstream Impact
- Dramatically reduces material creation time
- Enables artist-friendly material workflows
- Provides foundation for advanced rendering techniques
- Makes PBR rendering accessible to all developers

## Future Extensions

### Advanced Material Features
- Layered materials with blending
- Procedural material generation
- Material instancing for variations
- Multi-pass material effects

### Tool Integration
- Visual material editor
- Real-time material preview
- Material optimization analyzer
- Asset conversion tools

### Rendering Enhancements
- Material-specific optimizations
- Dynamic material LOD
- Material streaming for large worlds
- GPU material evaluation

The unified material system transforms content creation in monarch-gpu, providing physically-based rendering with minimal effort while maintaining full flexibility for advanced use cases.