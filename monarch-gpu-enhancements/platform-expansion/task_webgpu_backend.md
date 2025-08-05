# Task: WebGPU Backend Implementation

**Task ID**: WEBGPU-001  
**Priority**: Medium  
**Category**: Platform Expansion  
**Estimated Effort**: 4-6 weeks  
**Dependencies**: None (parallel to other backends)  

## Executive Summary

Implement a WebGPU backend for monarch-gpu, enabling deployment to web browsers while maintaining the same ergonomic API surface. This opens the web platform for high-performance graphics applications, supporting both WebAssembly deployment and progressive web applications with native-like graphics performance.

## Problem Statement

### Current Limitations
- **No Web Deployment**: Cannot target browsers or web platforms
- **Missing Market Segment**: Web applications increasingly demand high-performance graphics  
- **Limited Distribution**: Desktop/mobile only limits accessibility
- **No Progressive Web Apps**: Cannot create web-native graphics applications
- **Educational Barriers**: No easy way to share interactive graphics demos

### Web Platform Opportunity
- **Broad Reach**: Universal access without installation requirements
- **Rapid Deployment**: Instant updates and cross-platform distribution
- **Educational Value**: Easy sharing of graphics programming examples
- **Progressive Enhancement**: Graceful fallback from native applications
- **WebXR Integration**: VR/AR experiences in browsers

## Technical Requirements

### Functional Requirements

**1. Web-Compatible API Surface**
```rust
// Same API works in WebAssembly
let renderer = WebGpuApi::initialize(RendererCreateDesc {
    application_name: "Web Graphics App",
    application_version: 1,
    raw_display_handle: None, // Canvas-based
    enable_validation: cfg!(debug_assertions),
})?;

// Canvas surface creation for web
let canvas_surface = renderer.create_canvas_surface("canvas-id")?;
let device_resources = renderer.create_device(device_desc)?;
let swapchain = renderer.create_swapchain(swapchain_desc)?;

// Identical rendering API
let frame = dispatcher.begin_frame(frame_desc)?;
let pass = frame.begin_rendering(pass_desc)?;
pass.draw(&draw_desc)?;
frame.submit()?;
```

**2. WebAssembly Integration**
```rust
// WebAssembly-friendly resource management
#[wasm_bindgen]
pub struct WebGraphicsApp {
    renderer: WebGpuApi,
    frame_count: u32,
}

#[wasm_bindgen]
impl WebGraphicsApp {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas_id: &str) -> Result<WebGraphicsApp, JsValue> {
        console_error_panic_hook::set_once();
        
        let renderer = WebGpuApi::initialize(RendererCreateDesc::default())?;
        let surface = renderer.create_canvas_surface(canvas_id)?;
        
        Ok(WebGraphicsApp {
            renderer,
            frame_count: 0,
        })
    }
    
    #[wasm_bindgen]
    pub fn render_frame(&mut self) -> Result<(), JsValue> {
        // Same rendering logic as native
        self.frame_count += 1;
        Ok(())
    }
    
    #[wasm_bindgen]
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        // Handle canvas resize
        Ok(())
    }
}
```

**3. Progressive Web App Support**
```rust
// Service worker integration for caching
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = navigator)]
    type ServiceWorker;
    
    #[wasm_bindgen(method, getter)]
    fn serviceWorker(this: &Navigator) -> ServiceWorker;
}

impl WebGpuRenderer {
    /// Register service worker for offline graphics apps
    pub async fn register_service_worker(&self) -> Result<(), JsValue> {
        // Cache shaders, textures, and other assets
    }
    
    /// Handle online/offline state changes
    pub fn handle_connection_change(&mut self, online: bool) -> Result<(), Error> {
        if online {
            // Sync with server, update assets
        } else {
            // Use cached resources only
        }
        Ok(())
    }
}
```

### Technical Architecture

**1. WebGPU API Integration**
```rust
// Use wgpu crate for WebGPU access
use wgpu::{
    Device, Queue, Surface, TextureFormat, CommandBuffer,
    RenderPipeline, ComputePipeline, Buffer, Texture, Sampler,
    RenderPass, ComputePass, BindGroup, BindGroupLayout,
};

/// WebGPU implementation of the Api trait
pub struct WebGpuApi {
    instance: wgpu::Instance,
    adapter: Option<wgpu::Adapter>,
}

impl Api for WebGpuApi {
    type Renderer = WebGpuRenderer;
    type Surface = WebGpuSurface;
    type ResourceManager = WebGpuResourceManager;
    type Swapchain = WebGpuSwapchain;
    type Dispatcher = WebGpuDispatcher;
    type Frame = WebGpuFrame;
    type PassRenderer = WebGpuPassRenderer;
    
    fn initialize(create_desc: RendererCreateDesc) -> Result<Self::Renderer, Box<dyn Error>> {
        WebGpuRenderer::new(create_desc)
    }
}
```

**2. Canvas Surface Integration**
```rust
/// WebGPU surface targeting HTML canvas
pub struct WebGpuSurface {
    surface: wgpu::Surface,
    canvas: web_sys::HtmlCanvasElement,
    config: wgpu::SurfaceConfiguration,
}

impl Surface for WebGpuSurface {
    type A = WebGpuApi;
}

impl WebGpuSurface {
    pub fn from_canvas_id(instance: &wgpu::Instance, canvas_id: &str) -> Result<Self, Error> {
        let window = web_sys::window().ok_or("No window")?;
        let document = window.document().ok_or("No document")?;
        let canvas = document
            .get_element_by_id(canvas_id)
            .ok_or("Canvas not found")?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .map_err(|_| "Element is not a canvas")?;
        
        #[cfg(target_arch = "wasm32")]
        let surface = instance.create_surface_from_canvas(&canvas)?;
        
        Ok(WebGpuSurface {
            surface,
            canvas,
            config: wgpu::SurfaceConfiguration::default(),
        })
    }
    
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), Error> {
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        
        self.config.width = width;
        self.config.height = height;
        
        // Reconfigure surface
        Ok(())
    }
}
```

**3. WebGPU Resource Management**
```rust
/// WebGPU-specific resource manager
pub struct WebGpuResourceManager {
    device: wgpu::Device,
    queue: wgpu::Queue,
    // Resource storage matching other backends
    buffers: slotmap::SlotMap<slotmap::DefaultKey, wgpu::Buffer>,
    textures: slotmap::SlotMap<slotmap::DefaultKey, wgpu::Texture>,
    samplers: slotmap::SlotMap<slotmap::DefaultKey, wgpu::Sampler>,
    bind_groups: slotmap::SlotMap<slotmap::DefaultKey, wgpu::BindGroup>,
    shaders: slotmap::SlotMap<slotmap::DefaultKey, WebGpuShader>,
}

impl ResourceManager for WebGpuResourceManager {
    type A = WebGpuApi;
    
    fn create_buffer(&mut self, buffer_desc: &BufferDesc) -> Result<Handle<Buffer>, Box<dyn Error>> {
        let wgpu_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: buffer_desc.debug_name.as_deref(),
            size: buffer_desc.size as u64,
            usage: convert_buffer_usage(buffer_desc.usage),
            mapped_at_creation: false,
        });
        
        let key = self.buffers.insert(wgpu_buffer);
        Ok(Handle::new(key))
    }
    
    fn create_texture(&mut self, texture_desc: &TextureDesc) -> Result<Handle<Texture>, Box<dyn Error>> {
        let wgpu_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: texture_desc.debug_name.as_deref(),
            size: wgpu::Extent3d {
                width: texture_desc.dimensions[0],
                height: texture_desc.dimensions[1],
                depth_or_array_layers: texture_desc.dimensions[2],
            },
            mip_level_count: texture_desc.mip_levels,
            sample_count: 1, // MSAA support separate
            dimension: wgpu::TextureDimension::D2,
            format: convert_image_format(texture_desc.format),
            usage: convert_image_usage(texture_desc.usage),
        });
        
        let key = self.textures.insert(wgpu_texture);
        Ok(Handle::new(key))
    }
}
```

**4. Shader Compilation Pipeline**
```rust
/// WebGPU shader handling with WGSL support
pub struct WebGpuShader {
    render_pipeline: Option<wgpu::RenderPipeline>,
    compute_pipeline: Option<wgpu::ComputePipeline>,
    bind_group_layouts: Vec<wgpu::BindGroupLayout>,
}

impl WebGpuResourceManager {
    fn create_shader(&mut self, shader_desc: &ShaderDesc) -> Result<Handle<Shader>, Box<dyn Error>> {
        match shader_desc {
            ShaderDesc::Graphics { vertex_shader, fragment_shader, graphics_state, .. } => {
                // Convert SPIR-V to WGSL or use naga for cross-compilation
                let vertex_module = self.create_shader_module(&vertex_shader.byte_code, "vertex")?;
                let fragment_module = self.create_shader_module(&fragment_shader.byte_code, "fragment")?;
                
                let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: shader_desc.debug_name(),
                    layout: Some(&self.create_pipeline_layout(shader_desc.bind_groups())?),
                    vertex: wgpu::VertexState {
                        module: &vertex_module,
                        entry_point: &vertex_shader.entry_point,
                        buffers: &convert_vertex_layout(&graphics_state.buffer_bindings),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &fragment_module,
                        entry_point: &fragment_shader.entry_point,
                        targets: &convert_color_targets(&graphics_state.color_formats),
                    }),
                    primitive: convert_primitive_state(graphics_state),
                    depth_stencil: convert_depth_stencil_state(graphics_state),
                    multisample: wgpu::MultisampleState::default(),
                    multiview: None,
                });
                
                let shader = WebGpuShader {
                    render_pipeline: Some(pipeline),
                    compute_pipeline: None,
                    bind_group_layouts: Vec::new(),
                };
                
                let key = self.shaders.insert(shader);
                Ok(Handle::new(key))
            },
            ShaderDesc::Compute { compute_shader, .. } => {
                // Similar for compute shaders
                todo!("Compute shader creation")
            },
            _ => Err("Unsupported shader type for WebGPU".into()),
        }
    }
    
    fn create_shader_module(&self, spirv_bytes: &[u8], stage: &str) -> Result<wgpu::ShaderModule, Error> {
        // Option 1: Use naga to convert SPIR-V to WGSL
        #[cfg(feature = "spirv-cross")]
        {
            let wgsl_source = spirv_to_wgsl(spirv_bytes)?;
            Ok(self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(stage),
                source: wgpu::ShaderSource::Wgsl(wgsl_source.into()),
            }))
        }
        
        // Option 2: Use SPIR-V directly (if supported)
        #[cfg(not(feature = "spirv-cross"))]
        {
            Ok(self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(stage),
                source: wgpu::ShaderSource::SpirV(spirv_bytes.into()),
            }))
        }
    }
}
```

## Implementation Plan

### Phase 1: Core WebGPU Integration (Week 1-2)

**1. Project Setup**
- Add wgpu dependency with web features
- Configure WebAssembly build pipeline
- Set up web development environment
- Basic WebGPU device initialization

**2. Canvas Surface Integration**
- HTML canvas element integration
- WebGPU surface creation from canvas
- Canvas resize handling
- Basic rendering setup

**3. Resource Management Foundation**
- Buffer creation with WebGPU
- Basic texture creation
- Handle-based resource storage
- Memory management for web constraints

### Phase 2: Rendering Pipeline (Week 2-3)

**1. Shader System**
- SPIR-V to WGSL conversion pipeline
- Graphics pipeline creation
- Shader module compilation
- Error handling and validation

**2. Command Recording**
- Frame and PassRenderer implementation
- Draw command recording
- Resource binding
- Command buffer submission

**3. Basic Examples**
- Triangle rendering in web browser
- Texture sampling example
- Simple animation loop
- Performance monitoring

### Phase 3: Advanced Features (Week 3-4)

**1. Compute Shader Support**
- Compute pipeline creation
- Compute shader dispatch
- Storage buffer management
- Compute/graphics synchronization

**2. Complete Feature Set**
- MSAA support (if implemented in core)
- Multiple render targets
- Depth testing and stencil
- Blending and advanced states

**3. Web-Specific Optimizations**
- Async resource loading
- Progressive asset streaming
- Memory-conscious resource management
- Frame rate optimization for browser

### Phase 4: WebAssembly Integration (Week 4-5)

**1. WASM Bindings**
- wasm-bindgen integration
- JavaScript API exposure
- TypeScript definitions
- NPM package preparation

**2. Progressive Web App Features**
- Service worker integration
- Offline resource caching
- Responsive design support
- Touch/pointer event handling

**3. Performance Optimization**
- WASM size optimization
- Asset loading strategies
- Memory pool management
- Frame pacing for smooth animation

### Phase 5: Testing & Deployment (Week 5-6)

**1. Cross-Browser Testing**
- Chrome/Chromium testing
- Firefox WebGPU support
- Safari WebGPU (when available)
- Mobile browser compatibility

**2. Deployment Pipeline**
- Automated WASM builds
- CDN deployment
- Example application hosting
- Performance monitoring setup

**3. Documentation and Examples**
- Web deployment guide
- Browser compatibility matrix
- Performance optimization guide
- Example application gallery

## Testing Strategy

### Unit Tests
```rust
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn test_webgpu_device_creation() {
    let renderer = WebGpuApi::initialize(RendererCreateDesc::default()).unwrap();
    assert!(renderer.device().is_some());
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test] 
fn test_canvas_surface_creation() {
    // Requires test HTML with canvas element
    let renderer = create_test_renderer();
    let surface = renderer.create_canvas_surface("test-canvas").unwrap();
    assert!(surface.is_valid());
}

#[test]
fn test_shader_spirv_to_wgsl_conversion() {
    let spirv_bytes = include_bytes!("../tests/shaders/test.vert.spv");
    let wgsl_source = spirv_to_wgsl(spirv_bytes).unwrap();
    
    // Verify WGSL is valid
    assert!(wgsl_source.contains("@vertex"));
}
```

### Integration Tests
```rust
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn test_triangle_rendering_web() {
    let app = WebGraphicsApp::new("test-canvas").unwrap();
    
    // Render several frames
    for _ in 0..10 {
        app.render_frame().unwrap();
    }
    
    // Verify rendering occurred (pixel validation)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn test_texture_loading_web() {
    let texture_data = load_test_texture_async().await;
    let texture = resource_manager.create_texture_from_data(&texture_data).unwrap();
    
    // Verify texture creation and usage
}
```

### Browser Testing
- Automated Playwright testing across browsers
- Performance benchmarking in different browsers
- Mobile browser compatibility testing
- WebGPU feature detection and fallbacks

## Success Criteria

### Functional Success
- [ ] All basic monarch-gpu examples work in browser
- [ ] Canvas surface creation and rendering functional
- [ ] Shader compilation (SPIR-V to WGSL) working
- [ ] Resource management works with web constraints
- [ ] Compute shaders functional in WebGPU

### Performance Success
- [ ] 60fps rendering for simple scenes
- [ ] WASM bundle size <2MB for basic applications
- [ ] Asset loading time <5 seconds for typical app
- [ ] Memory usage scales appropriately with content

### Platform Success
- [ ] Works in Chrome/Chromium with WebGPU enabled
- [ ] Firefox compatibility when WebGPU ships
- [ ] Mobile browser support where available
- [ ] Progressive web app deployment successful

### Developer Experience Success
- [ ] Same API surface as native backends
- [ ] Clear web deployment documentation
- [ ] TypeScript definitions for web integration
- [ ] Example applications demonstrate capabilities

## Web Platform Considerations

### Browser Compatibility
```rust
impl WebGpuApi {
    /// Check WebGPU availability and feature support
    pub async fn check_webgpu_support() -> WebGpuSupport {
        let navigator = web_sys::window().unwrap().navigator();
        
        if let Ok(gpu) = js_sys::Reflect::get(&navigator, &"gpu".into()) {
            if !gpu.is_undefined() {
                // WebGPU available
                WebGpuSupport::Available
            } else {
                WebGpuSupport::Unavailable
            }
        } else {
            WebGpuSupport::Unavailable
        }
    }
    
    /// Provide fallback options when WebGPU unavailable
    pub fn create_fallback_renderer() -> Result<Box<dyn FallbackRenderer>, Error> {
        // WebGL 2.0 fallback implementation
        // Or Canvas 2D for very basic graphics
        todo!("Fallback renderer implementation")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebGpuSupport {
    Available,
    Unavailable,
    ExperimentalOnly,
}
```

### Progressive Enhancement
```rust
/// Progressive web app configuration
#[wasm_bindgen]
pub struct PWAConfig {
    offline_capable: bool,
    cache_assets: bool,
    service_worker_enabled: bool,
}

impl WebGraphicsApp {
    /// Configure as progressive web app
    pub fn configure_pwa(&mut self, config: PWAConfig) -> Result<(), JsValue> {
        if config.service_worker_enabled {
            self.register_service_worker()?;
        }
        
        if config.cache_assets {
            self.setup_asset_caching()?;
        }
        
        Ok(())
    }
    
    /// Handle app installation prompt
    pub fn handle_install_prompt(&self) -> Result<(), JsValue> {
        // beforeinstallprompt event handling
        Ok(())
    }
}
```

## Risk Assessment

### Technical Risks
- **Medium**: WebGPU API stability (still evolving)
- **Medium**: Browser compatibility and rollout timeline
- **Low**: WASM performance overhead
- **Medium**: Shader cross-compilation complexity (SPIR-V to WGSL)

### Platform Risks
- **Medium**: WebGPU adoption timeline by browsers
- **Low**: WASM support (already universal)
- **Medium**: Mobile browser WebGPU support timeline
- **Low**: Progressive web app support

### Mitigation Strategies
- Track WebGPU specification development closely
- Implement WebGL 2.0 fallback for unsupported browsers
- Extensive testing on available WebGPU implementations
- Conservative feature adoption following spec stability
- Clear documentation of browser requirements

## Dependencies

### External Dependencies
- **wgpu**: Cross-platform WebGPU implementation
- **wasm-bindgen**: WebAssembly/JavaScript bindings
- **web-sys**: Web API bindings for Rust
- **js-sys**: JavaScript API bindings
- **console_error_panic_hook**: Better error reporting in browser

### Upstream Dependencies
- None - can implement independently

### Downstream Impact
- Enables web deployment for all monarch-gpu applications
- Opens educational and demo use cases
- Provides instant distribution without installation
- Enables progressive web app development

## Future Extensions

### WebXR Integration
```rust
/// WebXR support for VR/AR applications
#[wasm_bindgen]
impl WebGraphicsApp {
    /// Initialize WebXR session
    pub async fn start_xr_session(&mut self, mode: XRSessionMode) -> Result<(), JsValue> {
        // WebXR session creation and management
        // Stereo rendering setup
        // Hand tracking integration
    }
    
    /// Handle XR frame rendering
    pub fn render_xr_frame(&mut self, xr_frame: &XRFrame) -> Result<(), JsValue> {
        // VR/AR specific rendering pipeline
        Ok(())
    }
}
```

### Advanced Web Features
- WebCodecs integration for video processing
- WebAudio integration for spatial audio
- WebRTC for multiplayer graphics applications
- File System Access API for asset management
- Persistent storage for large assets

### Performance Enhancements
- WebAssembly SIMD utilization
- SharedArrayBuffer for multi-threaded rendering
- OffscreenCanvas for worker thread rendering
- Streaming asset loading with compression
- Advanced caching strategies

The WebGPU backend opens monarch-gpu to the vast web platform, enabling instant access to high-performance graphics applications without installation barriers while maintaining the same ergonomic API surface.