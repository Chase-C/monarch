# Task: GPU Profiling & Performance Analysis

**Task ID**: PROFILING-001  
**Priority**: Medium  
**Category**: Performance  
**Estimated Effort**: 3-4 weeks  
**Dependencies**: None  

## Executive Summary

Implement comprehensive GPU profiling and performance analysis tools for monarch-gpu, enabling developers to identify bottlenecks, optimize rendering performance, and validate optimizations. This provides both runtime profiling APIs and development-time analysis tools integrated with the graphics pipeline.

## Problem Statement

### Current Limitations
- **No Performance Visibility**: Developers cannot see GPU timing or bottlenecks
- **Manual Optimization**: No data-driven approach to performance tuning
- **Black Box Rendering**: GPU work is opaque to developers
- **No Validation Tools**: Cannot verify optimization effectiveness
- **Debugging Difficulty**: Performance issues hard to diagnose

### Impact
- **Development Time**: Hours spent guessing at performance issues
- **Optimization Quality**: Suboptimal performance due to lack of data
- **Debugging Complexity**: GPU problems difficult to identify and fix
- **Validation**: Cannot prove optimization effectiveness

## Technical Requirements

### Functional Requirements

**1. GPU Timeline Profiling**
```rust
// Automatic GPU profiling integration
let profiler = GPUProfiler::new(&device)?
    .enable_timing(true)
    .enable_memory_tracking(true)
    .enable_pipeline_stats(true);

// Automatic pass profiling
let frame = dispatcher.begin_frame(frame_desc)?;
let shadow_pass = frame.begin_rendering(shadow_pass_desc)?
    .with_profiler_label("Shadow Mapping"); // Automatic timing

shadow_pass.draw(&shadow_draws)?;
frame.end_rendering(shadow_pass)?;

let lighting_pass = frame.begin_rendering(lighting_pass_desc)?
    .with_profiler_label("Deferred Lighting");

lighting_pass.draw(&lighting_draws)?;
frame.end_rendering(lighting_pass)?;

frame.submit()?;

// Get profiling results
let frame_profile = profiler.get_frame_results()?;
println!("Shadow pass: {:.2}ms", frame_profile.pass("Shadow Mapping").duration_ms());
println!("Lighting pass: {:.2}ms", frame_profile.pass("Deferred Lighting").duration_ms());
```

**2. Pipeline Performance Analysis**
```rust
// Detailed pipeline performance breakdown
let pipeline_profiler = PipelineProfiler::new()
    .track_vertex_processing(true)
    .track_fragment_processing(true)
    .track_compute_dispatch(true)
    .track_memory_bandwidth(true);

// Profile specific draw calls
pass_renderer.draw(&DrawDesc::Graphics {
    shader: complex_shader,
    triangles: 10000,
    // ... other fields
}.with_profiler_context(&pipeline_profiler))?;

let draw_profile = pipeline_profiler.get_draw_results()?;
println!("Vertex shader: {:.2}ms", draw_profile.vertex_time());
println!("Fragment shader: {:.2}ms", draw_profile.fragment_time());  
println!("Memory bandwidth: {:.2} GB/s", draw_profile.memory_bandwidth());
println!("GPU utilization: {:.1}%", draw_profile.gpu_utilization());
```

**3. Memory Usage Tracking**
```rust
// GPU memory profiling
let memory_profiler = MemoryProfiler::new(&resource_manager)?;

// Automatic resource tracking
let large_texture = resource_manager.create_texture(&TextureDesc::default()
    .dimensions([4096, 4096, 1])
    .format(ImageFormat::R8G8B8A8SRGB)
    .with_memory_profiler(&memory_profiler))?;

let buffer = resource_manager.create_buffer(&BufferDesc::default()
    .size(1024 * 1024) // 1MB
    .with_memory_profiler(&memory_profiler))?;

// Get memory usage statistics
let memory_stats = memory_profiler.get_statistics()?;
println!("Total GPU memory: {} MB", memory_stats.total_memory_mb());
println!("Used memory: {} MB", memory_stats.used_memory_mb());
println!("Texture memory: {} MB", memory_stats.texture_memory_mb());
println!("Buffer memory: {} MB", memory_stats.buffer_memory_mb());
println!("Memory fragmentation: {:.1}%", memory_stats.fragmentation_percentage());
```

**4. Performance Bottleneck Detection**
```rust
// Automatic bottleneck analysis
let bottleneck_analyzer = BottleneckAnalyzer::new()
    .vertex_threshold(5.0) // ms
    .fragment_threshold(10.0) // ms
    .memory_bandwidth_threshold(0.8) // 80% utilization
    .enable_recommendations(true);

// Analyze frame performance
let frame_analysis = bottleneck_analyzer.analyze_frame(&frame_profile)?;

for bottleneck in frame_analysis.bottlenecks() {
    match bottleneck.bottleneck_type() {
        BottleneckType::VertexProcessing => {
            println!("Vertex bottleneck in {}: {} triangles/ms", 
                bottleneck.pass_name(), bottleneck.triangle_throughput());
            println!("Recommendation: {}", bottleneck.recommendation());
        },
        BottleneckType::FragmentProcessing => {
            println!("Fragment bottleneck in {}: {} pixels/ms",
                bottleneck.pass_name(), bottleneck.pixel_throughput());
        },
        BottleneckType::MemoryBandwidth => {
            println!("Memory bandwidth bottleneck: {:.1}% utilization",
                bottleneck.bandwidth_utilization() * 100.0);
        },
    }
}
```

### Technical Architecture

**1. GPU Timing Infrastructure**
```rust
/// GPU profiler using timestamp queries
pub struct GPUProfiler {
    /// Vulkan device for queries
    device: Arc<ash::Device>,
    /// Timestamp query pool
    query_pool: vk::QueryPool,
    /// Current query index
    query_index: AtomicU32,
    /// Query results buffer
    results_buffer: Vec<u64>,
    /// Profiling events
    events: Mutex<Vec<ProfileEvent>>,
    /// Profiler configuration
    config: ProfilerConfig,
}

impl GPUProfiler {
    /// Begin timing a GPU operation
    pub fn begin_timing(&self, command_buffer: vk::CommandBuffer, label: &str) -> ProfileHandle {
        let query_id = self.query_index.fetch_add(2, Ordering::Relaxed);
        
        // Write timestamp before operation
        unsafe {
            self.device.cmd_write_timestamp(
                command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                self.query_pool,
                query_id
            );
        }
        
        ProfileHandle {
            profiler: self,
            query_id,
            label: label.to_string(),
            command_buffer,
        }
    }
    
    /// Collect timing results
    pub fn collect_results(&mut self) -> Result<FrameProfile, Error> {
        // Get query results
        let query_count = self.query_index.load(Ordering::Relaxed);
        self.results_buffer.resize(query_count as usize, 0);
        
        unsafe {
            self.device.get_query_pool_results(
                self.query_pool,
                0,
                &mut self.results_buffer,
                vk::QueryResultFlags::TYPE_64
            )?;
        }
        
        // Convert timestamps to timing data
        let events = self.events.lock().unwrap();
        let mut pass_timings = HashMap::new();
        
        for event in events.iter() {
            let start_time = self.results_buffer[event.start_query as usize];
            let end_time = self.results_buffer[event.end_query as usize];
            let duration_ns = end_time - start_time;
            
            pass_timings.insert(event.label.clone(), PassTiming {
                duration_ns,
                start_time,
                end_time,
            });
        }
        
        Ok(FrameProfile::new(pass_timings))
    }
}

/// Handle for GPU timing scope
pub struct ProfileHandle<'a> {
    profiler: &'a GPUProfiler,
    query_id: u32,
    label: String,
    command_buffer: vk::CommandBuffer,
}

impl Drop for ProfileHandle<'_> {
    fn drop(&mut self) {
        // Write end timestamp
        unsafe {
            self.profiler.device.cmd_write_timestamp(
                self.command_buffer,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                self.profiler.query_pool,
                self.query_id + 1
            );
        }
        
        // Record event
        self.profiler.events.lock().unwrap().push(ProfileEvent {
            label: self.label.clone(),
            start_query: self.query_id,
            end_query: self.query_id + 1,
        });
    }
}
```

**2. Pipeline Statistics Collection**
```rust
/// Pipeline statistics profiler
pub struct PipelineStatsProfiler {
    /// Pipeline statistics query pool
    stats_query_pool: vk::QueryPool,
    /// Statistics results
    stats_results: Vec<vk::QueryPipelineStatisticFlags>,
    /// Active statistics tracking
    active_stats: HashMap<String, PipelineStats>,
}

impl PipelineStatsProfiler {
    /// Begin pipeline statistics collection
    pub fn begin_stats(&self, command_buffer: vk::CommandBuffer, label: &str) -> StatsHandle {
        let query_id = self.allocate_query_id();
        
        unsafe {
            self.device.cmd_begin_query(
                command_buffer,
                self.stats_query_pool,
                query_id,
                vk::QueryControlFlags::empty()
            );
        }
        
        StatsHandle {
            profiler: self,
            query_id,
            label: label.to_string(),
            command_buffer,
        }
    }
    
    /// Get collected pipeline statistics
    pub fn get_stats(&self, label: &str) -> Option<&PipelineStats> {
        self.active_stats.get(label)
    }
}

/// Pipeline statistics data
#[derive(Debug, Clone)]
pub struct PipelineStats {
    /// Vertices processed
    pub vertices_processed: u64,
    /// Primitives generated
    pub primitives_generated: u64,
    /// Vertex shader invocations
    pub vertex_shader_invocations: u64,
    /// Fragment shader invocations
    pub fragment_shader_invocations: u64,
    /// Compute shader invocations  
    pub compute_shader_invocations: u64,
}
```

**3. Memory Profiling System**
```rust
/// GPU memory usage profiler
pub struct MemoryProfiler {
    /// Resource allocations
    allocations: Mutex<HashMap<u64, AllocationInfo>>,
    /// Memory statistics
    stats: AtomicMemoryStats,
    /// Device memory properties
    memory_properties: vk::PhysicalDeviceMemoryProperties,
}

impl MemoryProfiler {
    /// Track resource allocation
    pub fn track_allocation(&self, resource_id: u64, info: AllocationInfo) {
        self.allocations.lock().unwrap().insert(resource_id, info);
        self.stats.add_allocation(info.size, info.memory_type);
    }
    
    /// Track resource deallocation
    pub fn track_deallocation(&self, resource_id: u64) {
        if let Some(info) = self.allocations.lock().unwrap().remove(&resource_id) {
            self.stats.remove_allocation(info.size, info.memory_type);
        }
    }
    
    /// Get current memory statistics
    pub fn get_memory_stats(&self) -> MemoryStats {
        let allocations = self.allocations.lock().unwrap();
        
        let mut texture_memory = 0u64;
        let mut buffer_memory = 0u64;
        let mut total_allocations = 0usize;
        
        for info in allocations.values() {
            match info.resource_type {
                ResourceType::Texture => texture_memory += info.size,
                ResourceType::Buffer => buffer_memory += info.size,
            }
            total_allocations += 1;
        }
        
        MemoryStats {
            total_memory: texture_memory + buffer_memory,
            texture_memory,
            buffer_memory,
            allocation_count: total_allocations,
            fragmentation: self.calculate_fragmentation(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AllocationInfo {
    pub size: u64,
    pub memory_type: u32,
    pub resource_type: ResourceType,
    pub debug_name: Option<String>,
    pub allocated_at: Instant,
}
```

**4. Performance Analysis and Recommendations**
```rust
/// Automated performance analysis
pub struct PerformanceAnalyzer {
    /// Bottleneck detection thresholds
    thresholds: AnalysisThresholds,
    /// Historical performance data
    history: VecDeque<FrameProfile>,
    /// Recommendation engine
    recommender: RecommendationEngine,
}

impl PerformanceAnalyzer {
    /// Analyze frame performance and provide recommendations
    pub fn analyze_frame(&mut self, profile: &FrameProfile) -> AnalysisResult {
        self.history.push_back(profile.clone());
        
        // Keep recent history only
        if self.history.len() > 120 { // 2 seconds at 60fps
            self.history.pop_front();
        }
        
        let mut analysis = AnalysisResult::new();
        
        // Check for bottlenecks
        self.detect_vertex_bottlenecks(profile, &mut analysis);
        self.detect_fragment_bottlenecks(profile, &mut analysis);
        self.detect_memory_bottlenecks(profile, &mut analysis);
        self.detect_synchronization_issues(profile, &mut analysis);
        
        // Generate recommendations
        analysis.recommendations = self.recommender.generate_recommendations(&analysis);
        
        analysis
    }
    
    /// Detect vertex processing bottlenecks
    fn detect_vertex_bottlenecks(&self, profile: &FrameProfile, analysis: &mut AnalysisResult) {
        for (pass_name, timing) in profile.pass_timings() {
            if let Some(stats) = profile.get_pipeline_stats(pass_name) {
                let vertices_per_ms = stats.vertices_processed as f64 / timing.duration_ms();
                
                if vertices_per_ms < self.thresholds.min_vertex_throughput {
                    analysis.add_bottleneck(Bottleneck {
                        bottleneck_type: BottleneckType::VertexProcessing,
                        severity: BottleneckSeverity::from_ratio(
                            vertices_per_ms / self.thresholds.min_vertex_throughput
                        ),
                        pass_name: pass_name.clone(),
                        details: format!("Low vertex throughput: {:.0} vertices/ms", vertices_per_ms),
                    });
                }
            }
        }
    }
}

/// Performance recommendation engine
pub struct RecommendationEngine {
    /// Recommendation rules
    rules: Vec<Box<dyn RecommendationRule>>,
}

impl RecommendationEngine {
    /// Generate performance recommendations
    pub fn generate_recommendations(&self, analysis: &AnalysisResult) -> Vec<Recommendation> {
        let mut recommendations = Vec::new();
        
        for rule in &self.rules {
            if let Some(recommendation) = rule.evaluate(analysis) {
                recommendations.push(recommendation);
            }
        }
        
        // Sort by priority
        recommendations.sort_by_key(|r| r.priority);
        recommendations
    }
}

/// Individual recommendation rule
pub trait RecommendationRule {
    fn evaluate(&self, analysis: &AnalysisResult) -> Option<Recommendation>;
}

/// Vertex bottleneck recommendation rule
pub struct VertexBottleneckRule;

impl RecommendationRule for VertexBottleneckRule {
    fn evaluate(&self, analysis: &AnalysisResult) -> Option<Recommendation> {
        let vertex_bottlenecks: Vec<_> = analysis.bottlenecks()
            .iter()
            .filter(|b| b.bottleneck_type == BottleneckType::VertexProcessing)
            .collect();
        
        if !vertex_bottlenecks.is_empty() {
            Some(Recommendation {
                title: "Optimize Vertex Processing".to_string(),
                description: "Vertex shader appears to be a bottleneck".to_string(),
                suggestions: vec![
                    "Reduce vertex shader complexity".to_string(),
                    "Use lower LOD meshes for distant objects".to_string(),
                    "Consider GPU-driven culling to reduce vertex load".to_string(),
                ],
                priority: RecommendationPriority::High,
                estimated_impact: ImpactEstimate::High,
            })
        } else {
            None
        }
    }
}
```

## Implementation Plan

### Phase 1: Basic GPU Timing (Week 1)
- Implement GPU timestamp queries
- Basic frame profiling infrastructure  
- Integration with existing rendering API
- Simple timing results collection

### Phase 2: Pipeline Statistics (Week 2)
- Pipeline statistics query integration
- Detailed draw call profiling
- GPU utilization metrics
- Performance data collection

### Phase 3: Memory Profiling (Week 2-3)
- Memory allocation tracking
- Resource usage monitoring
- Fragmentation analysis
- Memory optimization insights

### Phase 4: Analysis & Recommendations (Week 3-4)
- Bottleneck detection system
- Performance analysis engine
- Recommendation generation
- Integration with examples and documentation

## Success Criteria

### Functionality Success
- [ ] Accurate GPU timing with <1% overhead
- [ ] Pipeline statistics collection working
- [ ] Memory usage tracking comprehensive
- [ ] Bottleneck detection identifies real issues
- [ ] Recommendations provide actionable insights

### Performance Success
- [ ] Profiling overhead <2% in optimized builds
- [ ] Real-time profiling at 60fps
- [ ] Memory tracking scales to large scenes
- [ ] Analysis completes in <10ms per frame

### Developer Experience Success
- [ ] Clear, actionable performance insights
- [ ] Easy integration with existing code
- [ ] Comprehensive documentation and examples
- [ ] Useful recommendations for optimization

This GPU profiling system will provide developers with the insights needed to optimize their rendering performance systematically and effectively.