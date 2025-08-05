# Task: Advanced Debugging & Validation Tools

**Task ID**: DEBUGGING-001  
**Priority**: Low  
**Category**: Developer Experience  
**Estimated Effort**: 2-3 weeks  
**Dependencies**: GPU Profiling (recommended)  

## Executive Summary

Implement comprehensive debugging and validation tools for monarch-gpu, including GPU debugging integration, resource validation, render debugging visualization, and performance diagnostics. This provides developers with powerful tools to identify and fix graphics issues quickly and efficiently.

## Problem Statement

### Current Limitations
- **Limited Debugging**: No GPU-specific debugging capabilities
- **Opaque Failures**: Graphics errors provide little diagnostic information
- **No Validation**: Resource usage errors not caught until runtime
- **Missing Visualization**: No way to visualize render pipeline or debug rendering
- **Poor Error Context**: Errors don't provide sufficient context for fixing

### Developer Pain Points
- Graphics bugs are extremely difficult to diagnose and fix
- Resource leaks and validation errors hard to track down
- Performance issues identified only after significant development time
- No visual feedback for render pipeline debugging
- Error messages require deep graphics expertise to understand

## Technical Requirements

### Functional Requirements

**1. GPU Debugging Integration**
```rust
// Debug layer integration with detailed validation
let debug_renderer = RendererCreateDesc::default()
    .enable_validation(true)
    .enable_gpu_debug_markers(true)
    .enable_resource_tracking(true)
    .debug_callback(|severity, message, user_data| {
        match severity {
            DebugSeverity::Error => error!("GPU Error: {}", message),
            DebugSeverity::Warning => warn!("GPU Warning: {}", message),
            DebugSeverity::Info => debug!("GPU Info: {}", message),
        }
    });

// Automatic debug markers for passes
let frame = dispatcher.begin_frame(frame_desc)?;
frame.begin_debug_region("Shadow Pass", Color::RED)?;
let shadow_pass = frame.begin_rendering(shadow_pass_desc)?;
// ... rendering
frame.end_debug_region()?;
```

**2. Resource Validation System**
```rust
// Comprehensive resource validation
let validator = ResourceValidator::new()
    .enable_leak_detection(true)
    .enable_usage_validation(true)
    .enable_synchronization_checks(true);

// Automatic validation on resource operations
let texture = resource_manager.create_texture(&TextureDesc::default()
    .dimensions([1024, 1024, 1])
    .usage(ImageUsage::Color | ImageUsage::Sampled)
    .with_validator(&validator))?; // Validates creation parameters

// Usage validation
pass_renderer.draw(&DrawDesc::Graphics {
    vertex_buffer: Some(invalid_buffer), // Validation error caught here
    // ...
})?; // ValidationError: Buffer not suitable for vertex usage
```

**3. Render Pipeline Visualization**
```rust
// Visual debugging of render pipeline
let render_debugger = RenderDebugger::new()
    .enable_wireframe_overlay(true)
    .enable_overdraw_visualization(true)
    .enable_depth_buffer_visualization(true)
    .enable_normal_visualization(true);

// Debug visualization passes
let debug_frame = render_debugger.create_debug_frame(&regular_frame)?;

// Visualize different aspects
debug_frame.visualize_overdraw()?; // Heatmap of pixel overdraw
debug_frame.visualize_depth_complexity()?; // Depth buffer visualization
debug_frame.visualize_normals()?; // World-space normal visualization
debug_frame.visualize_wireframe()?; // Wireframe overlay
```

**4. Performance Diagnostics**
```rust
// Integrated performance diagnostics
let perf_diagnostics = PerformanceDiagnostics::new()
    .enable_frame_time_tracking(true)
    .enable_memory_leak_detection(true)
    .enable_gpu_hang_detection(true)
    .alert_threshold(Duration::from_millis(20)); // 50fps target

// Automatic issue detection
perf_diagnostics.run_diagnostics(&frame_data, |issue| {
    match issue {
        PerformanceIssue::FrameTimeSpike { duration, cause } => {
            warn!("Frame time spike: {}ms, cause: {:?}", duration.as_millis(), cause);
        },
        PerformanceIssue::MemoryLeak { resource_type, leak_rate } => {
            error!("Memory leak detected: {} leaking at {} MB/s", resource_type, leak_rate);
        },
        PerformanceIssue::GPUHang { last_operation } => {
            error!("GPU hang detected after operation: {}", last_operation);
        },
    }
});
```

### Technical Architecture

**1. Debug Layer Integration**
```rust
/// Comprehensive debug layer with validation
pub struct DebugLayer {
    /// Vulkan debug utils messenger
    debug_messenger: vk::DebugUtilsMessengerEXT,
    /// Debug callbacks
    callbacks: Vec<Box<dyn Fn(DebugMessage) + Send + Sync>>,
    /// Validation settings
    validation_settings: ValidationSettings,
    /// Debug marker support
    debug_markers: bool,
}

impl DebugLayer {
    pub fn new(instance: &ash::Instance, settings: ValidationSettings) -> Result<Self, Error> {
        let debug_info = vk::DebugUtilsMessengerCreateInfoEXT::builder()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                | vk::DebugUtilsMessageSeverityFlagsEXT::INFO
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE
            )
            .pfn_user_callback(Some(debug_callback));

        let debug_utils_loader = ash::extensions::ext::DebugUtils::new(&entry, instance);
        let debug_messenger = unsafe {
            debug_utils_loader.create_debug_utils_messenger(&debug_info, None)?
        };

        Ok(DebugLayer {
            debug_messenger,
            callbacks: Vec::new(),
            validation_settings: settings,
            debug_markers: false,
        })
    }
    
    /// Begin debug region with color coding
    pub fn begin_debug_region(&self, command_buffer: vk::CommandBuffer, name: &str, color: [f32; 4]) {
        if self.debug_markers {
            let debug_label = vk::DebugUtilsLabelEXT::builder()
                .label_name(&CString::new(name).unwrap())
                .color(color);
            
            unsafe {
                self.debug_utils_loader.cmd_begin_debug_utils_label(command_buffer, &debug_label);
            }
        }
    }
    
    /// Insert debug marker
    pub fn insert_debug_marker(&self, command_buffer: vk::CommandBuffer, name: &str, color: [f32; 4]) {
        if self.debug_markers {
            let debug_label = vk::DebugUtilsLabelEXT::builder()
                .label_name(&CString::new(name).unwrap())
                .color(color);
            
            unsafe {
                self.debug_utils_loader.cmd_insert_debug_utils_label(command_buffer, &debug_label);
            }
        }
    }
}

/// Debug message from validation layers
#[derive(Debug, Clone)]
pub struct DebugMessage {
    pub severity: DebugSeverity,
    pub message_type: DebugMessageType,
    pub message: String,
    pub objects: Vec<DebugObject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugSeverity {
    Verbose,
    Info,
    Warning,
    Error,
}
```

**2. Resource Validation Framework**
```rust
/// Resource usage validator
pub struct ResourceValidator {
    /// Active resource tracking
    active_resources: Mutex<HashMap<u64, ResourceInfo>>,
    /// Validation rules
    validation_rules: Vec<Box<dyn ValidationRule>>,
    /// Leak detection settings
    leak_detection: LeakDetectionSettings,
}

impl ResourceValidator {
    /// Validate resource creation parameters
    pub fn validate_creation<T>(&self, desc: &T) -> Result<(), ValidationError> 
    where 
        T: ResourceDescriptor 
    {
        for rule in &self.validation_rules {
            rule.validate_creation(desc)?;
        }
        Ok(())
    }
    
    /// Validate resource usage
    pub fn validate_usage(&self, resource_id: u64, usage: ResourceUsage) -> Result<(), ValidationError> {
        let resources = self.active_resources.lock().unwrap();
        if let Some(resource_info) = resources.get(&resource_id) {
            if !resource_info.supports_usage(usage) {
                return Err(ValidationError::InvalidUsage {
                    resource_id,
                    attempted_usage: usage,
                    supported_usage: resource_info.supported_usage,
                });
            }
        }
        Ok(())
    }
    
    /// Detect resource leaks
    pub fn detect_leaks(&self) -> Vec<ResourceLeak> {
        let resources = self.active_resources.lock().unwrap();
        let mut leaks = Vec::new();
        let now = Instant::now();
        
        for (id, info) in resources.iter() {
            let age = now.duration_since(info.created_at);
            if age > self.leak_detection.max_resource_age && info.ref_count == 0 {
                leaks.push(ResourceLeak {
                    resource_id: *id,
                    resource_type: info.resource_type,
                    age,
                    debug_name: info.debug_name.clone(),
                });
            }
        }
        
        leaks
    }
}

/// Validation rule trait
pub trait ValidationRule: Send + Sync {
    fn validate_creation<T: ResourceDescriptor>(&self, desc: &T) -> Result<(), ValidationError>;
    fn validate_usage(&self, usage: ResourceUsage, info: &ResourceInfo) -> Result<(), ValidationError>;
}

/// Texture size validation rule
pub struct TextureSizeValidationRule {
    max_texture_size: u32,
}

impl ValidationRule for TextureSizeValidationRule {
    fn validate_creation<T: ResourceDescriptor>(&self, desc: &T) -> Result<(), ValidationError> {
        if let Some(texture_desc) = desc.as_texture_desc() {
            if texture_desc.dimensions[0] > self.max_texture_size || 
               texture_desc.dimensions[1] > self.max_texture_size {
                return Err(ValidationError::TextureTooLarge {
                    requested_size: [texture_desc.dimensions[0], texture_desc.dimensions[1]],
                    max_size: self.max_texture_size,
                });
            }
        }
        Ok(())
    }
}
```

**3. Render Debugging Visualization**
```rust
/// Visual debugging system for render pipeline
pub struct RenderDebugger {
    /// Debug visualization shaders
    debug_shaders: HashMap<DebugVisualization, Handle<Shader>>,
    /// Debug render targets
    debug_targets: HashMap<DebugVisualization, Handle<Texture>>,
    /// Visualization settings
    settings: DebugVisualizationSettings,
}

impl RenderDebugger {
    /// Create debug frame with visualization overlays
    pub fn create_debug_frame(&self, original_frame: &Frame) -> Result<DebugFrame, Error> {
        DebugFrame::new(original_frame, &self.debug_shaders, &self.settings)
    }
    
    /// Visualize overdraw as heatmap
    pub fn visualize_overdraw(&self, frame: &Frame) -> Result<Handle<Texture>, Error> {
        let overdraw_target = self.debug_targets.get(&DebugVisualization::Overdraw).unwrap();
        
        // Render with additive blending to accumulate overdraw
        let debug_pass = frame.begin_rendering(&PassRendererDesc::default()
            .color_attachments(vec![*overdraw_target])
            .blend_state(Some(AdditiveBlendState::new())))?;
        
        // Re-render all geometry with overdraw visualization shader
        for draw_call in frame.get_recorded_draws() {
            debug_pass.draw(&DrawDesc::Graphics {
                shader: self.debug_shaders[&DebugVisualization::Overdraw],
                triangles: draw_call.triangles,
                vertex_buffer: draw_call.vertex_buffer,
                index_buffer: draw_call.index_buffer,
                bind_groups: vec![], // No materials needed for overdraw
            })?;
        }
        
        frame.end_rendering(debug_pass)?;
        Ok(*overdraw_target)
    }
    
    /// Visualize depth buffer contents
    pub fn visualize_depth_buffer(&self, depth_texture: Handle<Texture>) -> Result<Handle<Texture>, Error> {
        let depth_viz_target = self.debug_targets.get(&DebugVisualization::DepthBuffer).unwrap();
        
        // Full-screen pass to visualize depth
        let depth_viz_pass = frame.begin_rendering(&PassRendererDesc::default()
            .color_attachments(vec![*depth_viz_target]))?;
        
        depth_viz_pass.draw(&DrawDesc::Graphics {
            shader: self.debug_shaders[&DebugVisualization::DepthBuffer],
            triangles: 1, // Full-screen triangle
            vertex_buffer: None,
            bind_groups: vec![depth_texture_bind_group],
            // ...
        })?;
        
        Ok(*depth_viz_target)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DebugVisualization {
    Wireframe,
    Overdraw,
    DepthBuffer,
    Normals,
    UVCoordinates,
    LightingOnly,
    AlbedoOnly,
}
```

**4. Performance Diagnostics Engine**
```rust
/// Performance issue detection and reporting
pub struct PerformanceDiagnostics {
    /// Frame timing history
    frame_times: VecDeque<Duration>,
    /// Resource allocation tracking
    allocation_tracker: AllocationTracker,
    /// GPU hang detection
    hang_detector: GPUHangDetector,
    /// Alert thresholds
    thresholds: DiagnosticThresholds,
}

impl PerformanceDiagnostics {
    /// Run comprehensive performance diagnostics
    pub fn run_diagnostics<F>(&mut self, frame_data: &FrameData, issue_callback: F) 
    where 
        F: Fn(PerformanceIssue)
    {
        // Check frame time spikes
        if let Some(spike) = self.detect_frame_time_spike(frame_data) {
            issue_callback(PerformanceIssue::FrameTimeSpike {
                duration: spike.duration,
                cause: spike.probable_cause,
            });
        }
        
        // Check for memory leaks
        if let Some(leak) = self.allocation_tracker.detect_leak() {
            issue_callback(PerformanceIssue::MemoryLeak {
                resource_type: leak.resource_type,
                leak_rate: leak.rate_mb_per_second,
            });
        }
        
        // Check for GPU hangs
        if self.hang_detector.check_for_hang().is_some() {
            issue_callback(PerformanceIssue::GPUHang {
                last_operation: self.hang_detector.last_operation().to_string(),
            });
        }
    }
    
    /// Detect frame time spikes and probable causes
    fn detect_frame_time_spike(&self, frame_data: &FrameData) -> Option<FrameTimeSpike> {
        if frame_data.total_time > self.thresholds.frame_time_spike_threshold {
            let probable_cause = if frame_data.gpu_time > frame_data.cpu_time * 2 {
                SpikeCause::GPUBottleneck
            } else if frame_data.draw_calls > self.thresholds.high_draw_call_count {
                SpikeCause::TooManyDrawCalls
            } else if frame_data.memory_allocations > self.thresholds.high_allocation_count {
                SpikeCause::MemoryAllocation
            } else {
                SpikeCause::Unknown
            };
            
            Some(FrameTimeSpike {
                duration: frame_data.total_time,
                probable_cause,
            })
        } else {
            None
        }
    }
}
```

## Implementation Plan

### Phase 1: Debug Layer Integration (Week 1)
- Vulkan validation layer integration
- Debug callback system
- Debug marker support
- Basic error reporting enhancement

### Phase 2: Resource Validation (Week 1-2)
- Resource tracking system
- Validation rule framework
- Leak detection
- Usage validation

### Phase 3: Visual Debugging (Week 2-3) 
- Debug visualization shaders
- Render pipeline debugging
- Overdraw and depth visualization
- Debug frame system

### Phase 4: Performance Diagnostics (Week 3)
- Frame time spike detection
- Memory leak detection
- GPU hang detection
- Diagnostic reporting system

## Success Criteria

### Developer Experience Success
- [ ] Debug information clearly identifies issues and solutions
- [ ] Visual debugging provides immediate insight into render problems
- [ ] Performance diagnostics catch issues before they become critical
- [ ] Validation errors prevent common mistakes

### Functionality Success
- [ ] Debug layer integration works across all platforms
- [ ] Resource validation catches all major error categories
- [ ] Visual debugging accurately represents render pipeline state
- [ ] Performance diagnostics provide actionable insights

This debugging and validation system will dramatically improve the development experience by catching issues early and providing clear, actionable feedback for fixing graphics problems.