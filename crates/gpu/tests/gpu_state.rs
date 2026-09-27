//! Integration tests for the `#[derive(GpuState)]` macro.

use monarch_gpu::{
    self as gpu, DeviceCapabilities, DispatchCapabilities, Dispatcher, GpuState, Priority, QueueFamilyInfo,
    RejectionReason,
};
// --- Minimal Mock API ---

#[derive(Clone, Debug)]
struct MockDispatcher;
struct MockInstance;
#[derive(Clone)]
struct MockSurface;
#[derive(Clone)]
struct MockResourceManager;
#[derive(Clone)]
struct MockSwapchain;
struct MockCommandBuffer;
struct MockPassRenderer;
struct MockApi;

impl gpu::Api for MockApi {
    type Instance = MockInstance;
    type Surface = MockSurface;
    type ResourceManager = MockResourceManager;
    type Swapchain = MockSwapchain;
    type Dispatcher = MockDispatcher;
    type CommandBuffer = MockCommandBuffer;
    fn initialize(_: gpu::InstanceCreateDesc) -> Result<Self::Instance, gpu::InstanceError> {
        unimplemented!()
    }
}

impl gpu::Instance for MockInstance {
    type A = MockApi;
    fn create_surface<W: raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle>(
        &self,
        _: &W,
    ) -> Result<MockSurface, gpu::InstanceError> {
        unimplemented!()
    }
    fn enumerate_devices(
        &self,
        _: Option<&MockSurface>,
    ) -> Result<Vec<gpu::DeviceDetails>, gpu::InstanceError> {
        unimplemented!()
    }
    fn create_device(
        &self,
        _: gpu::DeviceCreateDesc,
    ) -> Result<gpu::DeviceResources<MockApi>, gpu::DeviceCreationError> {
        unimplemented!()
    }
    fn create_swapchain(
        &self,
        _: gpu::SwapchainCreateDesc<MockApi>,
    ) -> Result<MockSwapchain, gpu::SwapchainError> {
        unimplemented!()
    }
    fn query_surface_details(
        &self,
        _: gpu::DeviceId,
        _: &MockSurface,
    ) -> Result<gpu::SurfaceDetails, gpu::InstanceError> {
        unimplemented!()
    }
}

impl gpu::Surface for MockSurface {
    type A = MockApi;
}

impl gpu::Swapchain for MockSwapchain {
    type A = MockApi;
    fn image_format(&self) -> gpu::ImageFormat {
        unimplemented!()
    }
    fn image_usage(&self) -> gpu::ImageUsage {
        unimplemented!()
    }
    fn extent(&self) -> gpu::Extent2D<u32> {
        unimplemented!()
    }
}

impl gpu::ResourceManager for MockResourceManager {
    type A = MockApi;
    fn create_shader(
        &mut self,
        _: &gpu::ShaderDesc,
    ) -> Result<gpu::Handle<gpu::Shader>, gpu::ResourceError> {
        unimplemented!()
    }
    fn create_buffer(
        &mut self,
        _: &gpu::BufferDesc,
    ) -> Result<gpu::Handle<gpu::Buffer>, gpu::ResourceError> {
        unimplemented!()
    }
    fn create_texture(
        &mut self,
        _: &gpu::TextureDesc,
    ) -> Result<gpu::Handle<gpu::Texture>, gpu::ResourceError> {
        unimplemented!()
    }
    fn create_sampler(
        &mut self,
        _: &gpu::SamplerDesc,
    ) -> Result<gpu::Handle<gpu::Sampler>, gpu::ResourceError> {
        unimplemented!()
    }
    fn create_semaphore(
        &mut self,
        _: &gpu::SemaphoreDesc,
    ) -> Result<gpu::Handle<gpu::Semaphore>, gpu::ResourceError> {
        unimplemented!()
    }
    fn destroy_shader(
        &mut self,
        _: gpu::Handle<gpu::Shader>,
    ) -> Result<(), gpu::ResourceError> {
        unimplemented!()
    }
    fn destroy_buffer(
        &mut self,
        _: gpu::Handle<gpu::Buffer>,
    ) -> Result<(), gpu::ResourceError> {
        unimplemented!()
    }
    fn destroy_texture(
        &mut self,
        _: gpu::Handle<gpu::Texture>,
    ) -> Result<(), gpu::ResourceError> {
        unimplemented!()
    }
    fn destroy_sampler(
        &mut self,
        _: gpu::Handle<gpu::Sampler>,
    ) -> Result<(), gpu::ResourceError> {
        unimplemented!()
    }
    fn destroy_semaphore(
        &mut self,
        _: gpu::Handle<gpu::Semaphore>,
    ) -> Result<(), gpu::ResourceError> {
        unimplemented!()
    }
    fn copy_slice_to_buffer<'a, T: Copy>(
        &self,
        _: gpu::SliceToBufferCopyDesc<'a, T>,
    ) -> Result<(), gpu::ResourceError> {
        unimplemented!()
    }
    fn buffer_gpu_ptr(
        &self,
        _: gpu::Handle<gpu::Buffer>,
    ) -> Result<u64, gpu::ResourceError> {
        unimplemented!()
    }
    fn sampler_bindless_index(
        &self,
        _: gpu::Handle<gpu::Sampler>,
    ) -> Result<u32, gpu::ResourceError> {
        unimplemented!()
    }
    fn texture_bindless_index(
        &self,
        _: gpu::Handle<gpu::Texture>,
    ) -> Result<u32, gpu::ResourceError> {
        unimplemented!()
    }
    fn capabilities(&self) -> &DeviceCapabilities {
        unimplemented!()
    }
}

impl gpu::Dispatcher for MockDispatcher {
    type A = MockApi;
    fn begin_command_buffer(&self) -> Result<MockCommandBuffer, gpu::SubmitError> {
        unimplemented!()
    }
    fn submit(
        &self,
        _: Vec<MockCommandBuffer>,
    ) -> Result<(), gpu::SubmitError> {
        Ok(())
    }
    fn take_gpu_timing(&self) -> Result<Option<gpu::GpuTiming>, gpu::SubmitError> {
        unimplemented!()
    }
    fn tag(&self) -> gpu::DispatcherTag {
        unimplemented!()
    }
}

impl gpu::CommandBuffer for MockCommandBuffer {
    type A = MockApi;
    type PassRenderer<'a> = MockPassRenderer;
    fn begin_gpu_timing(&mut self) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn begin_rendering(
        &mut self,
        _: gpu::PassRendererDesc,
    ) -> Result<Self::PassRenderer<'_>, gpu::RecordError> {
        unimplemented!()
    }
    fn bind_swapchain(
        &mut self,
        _: &MockSwapchain,
    ) -> Result<gpu::Handle<gpu::Texture>, gpu::SwapchainError> {
        unimplemented!()
    }
    fn dispatch_compute(
        &mut self,
        _: gpu::ComputeDispatchDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn dispatch_compute_indirect(
        &mut self,
        _: gpu::ComputeIndirectDispatchDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn copy_buffer(
        &mut self,
        _: &gpu::BufferCopyDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn copy_texture(
        &mut self,
        _: &gpu::TextureCopyDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn insert_barriers(
        &mut self,
        _: &[gpu::BarrierDesc],
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
}

impl gpu::PassRenderer for MockPassRenderer {
    type A = MockApi;
    fn draw(
        &mut self,
        _: &gpu::DrawDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn draw_indirect(
        &mut self,
        _: &gpu::IndirectDrawDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn draw_mesh(
        &mut self,
        _: &gpu::MeshDrawDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
    fn draw_mesh_indirect(
        &mut self,
        _: &gpu::MeshIndirectDrawDesc,
    ) -> Result<(), gpu::RecordError> {
        unimplemented!()
    }
}

// --- Test types ---

#[derive(gpu::GpuState)]
struct SimpleGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Transfer | Present)]
    pub main: A::Dispatcher,
}

#[derive(gpu::GpuState)]
struct TwoDispatcherGpu<A: gpu::Api> {
    #[dispatcher(Graphics | Compute | Present, priority = High)]
    pub graphics: A::Dispatcher,

    #[dispatcher(Transfer, priority = Low)]
    pub transfer: A::Dispatcher,
}

#[derive(gpu::GpuState)]
enum FallbackGpu<A: gpu::Api> {
    #[gpu(priority = 1, requires(mesh_shaders))]
    DedicatedTransfer {
        #[dispatcher(Graphics | Compute | Present, priority = High)]
        graphics: A::Dispatcher,

        #[dispatcher(Transfer, priority = Low)]
        transfer: A::Dispatcher,
    },

    #[gpu(priority = 2)]
    SingleQueue {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}

// --- Struct tests ---

#[test]
fn struct_gpu_descs_returns_single_config() {
    let descs = <SimpleGpu<MockApi> as GpuState>::gpu_descs();
    assert_eq!(descs.len(), 1);
    assert_eq!(descs[0].dispatchers.len(), 1);
    assert_eq!(
        descs[0].dispatchers[0].capabilities,
        DispatchCapabilities::Graphics
            | DispatchCapabilities::Compute
            | DispatchCapabilities::Transfer
            | DispatchCapabilities::Present
    );
}

#[test]
fn struct_two_dispatchers_gpu_descs() {
    let descs = <TwoDispatcherGpu<MockApi> as GpuState>::gpu_descs();
    assert_eq!(descs.len(), 1);
    assert_eq!(descs[0].dispatchers.len(), 2);
    assert_eq!(descs[0].dispatchers[0].priority, Priority::High);
    assert_eq!(descs[0].dispatchers[1].priority, Priority::Low);
    assert_eq!(descs[0].dispatchers[1].capabilities, DispatchCapabilities::Transfer);
}

#[test]
fn struct_select_variant_succeeds() {
    let families = [QueueFamilyInfo {
        capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute | DispatchCapabilities::Transfer,
        queue_count: 2,
        supports_present: true,
    }];
    let caps = DeviceCapabilities::default();
    let result = <SimpleGpu<MockApi> as GpuState>::select_variant(&families, &caps);
    assert_eq!(result.unwrap(), 0);
}

#[test]
fn struct_select_variant_fails() {
    let families = [QueueFamilyInfo {
        capabilities: DispatchCapabilities::Transfer,
        queue_count: 1,
        supports_present: false,
    }];
    let caps = DeviceCapabilities::default();
    let result = <SimpleGpu<MockApi> as GpuState>::select_variant(&families, &caps);
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err()[0].reason,
        RejectionReason::IncompatibleQueueFamilies
    );
}

#[test]
fn struct_from_dispatchers() {
    let gpu = <SimpleGpu<MockApi> as GpuState>::from_dispatchers(0, vec![MockDispatcher]);
    let _: &MockDispatcher = &gpu.main;
}

#[test]
#[should_panic(expected = "struct has exactly one variant")]
fn struct_from_dispatchers_wrong_variant() {
    <SimpleGpu<MockApi> as GpuState>::from_dispatchers(1, vec![MockDispatcher]);
}

#[test]
#[should_panic(expected = "expected 1 dispatchers")]
fn struct_from_dispatchers_wrong_count() {
    <SimpleGpu<MockApi> as GpuState>::from_dispatchers(0, vec![MockDispatcher, MockDispatcher]);
}

// --- Enum tests ---

#[test]
fn enum_gpu_descs_sorted_by_priority() {
    let descs = <FallbackGpu<MockApi> as GpuState>::gpu_descs();
    assert_eq!(descs.len(), 2);
    assert_eq!(descs[0].dispatchers.len(), 2); // DedicatedTransfer (priority=1)
    assert_eq!(descs[1].dispatchers.len(), 1); // SingleQueue (priority=2)
}

#[test]
fn enum_select_variant_prefers_higher_priority() {
    let families = [
        QueueFamilyInfo {
            capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute,
            queue_count: 1,
            supports_present: true,
        },
        QueueFamilyInfo {
            capabilities: DispatchCapabilities::Transfer,
            queue_count: 1,
            supports_present: false,
        },
    ];
    let caps = DeviceCapabilities { mesh_shaders: true };
    let result = <FallbackGpu<MockApi> as GpuState>::select_variant(&families, &caps);
    assert_eq!(result.unwrap(), 0); // DedicatedTransfer
}

#[test]
fn enum_select_variant_falls_back_without_mesh() {
    let families = [QueueFamilyInfo {
        capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute | DispatchCapabilities::Transfer,
        queue_count: 1,
        supports_present: true,
    }];
    let caps = DeviceCapabilities { mesh_shaders: false };
    let result = <FallbackGpu<MockApi> as GpuState>::select_variant(&families, &caps);
    assert_eq!(result.unwrap(), 1); // SingleQueue
}

#[test]
fn enum_select_variant_falls_back_insufficient_queues() {
    let families = [QueueFamilyInfo {
        capabilities: DispatchCapabilities::Graphics | DispatchCapabilities::Compute | DispatchCapabilities::Transfer,
        queue_count: 1,
        supports_present: true,
    }];
    let caps = DeviceCapabilities { mesh_shaders: true };
    let result = <FallbackGpu<MockApi> as GpuState>::select_variant(&families, &caps);
    assert_eq!(result.unwrap(), 1); // SingleQueue — DedicatedTransfer needs 2 dispatchers
}

#[test]
fn enum_select_variant_all_rejected() {
    let families = [QueueFamilyInfo {
        capabilities: DispatchCapabilities::Transfer,
        queue_count: 1,
        supports_present: false,
    }];
    let caps = DeviceCapabilities { mesh_shaders: false };
    let result = <FallbackGpu<MockApi> as GpuState>::select_variant(&families, &caps);
    let rejections = result.unwrap_err();
    assert_eq!(rejections.len(), 2);
    assert_eq!(rejections[0].reason, RejectionReason::MissingExtension("mesh_shaders"));
    assert_eq!(rejections[1].reason, RejectionReason::IncompatibleQueueFamilies);
}

#[test]
fn enum_from_dispatchers_variant_0() {
    let gpu = <FallbackGpu<MockApi> as GpuState>::from_dispatchers(0, vec![MockDispatcher, MockDispatcher]);
    match gpu {
        FallbackGpu::DedicatedTransfer { .. } => {},
        _ => panic!("Expected DedicatedTransfer"),
    }
}

#[test]
fn enum_from_dispatchers_variant_1() {
    let gpu = <FallbackGpu<MockApi> as GpuState>::from_dispatchers(1, vec![MockDispatcher]);
    match gpu {
        FallbackGpu::SingleQueue { .. } => {},
        _ => panic!("Expected SingleQueue"),
    }
}

#[test]
fn dispatcher_accepts_ordered_command_buffer_batches() {
    let gpu = <SimpleGpu<MockApi> as GpuState>::from_dispatchers(0, vec![MockDispatcher]);
    gpu.main.submit(vec![MockCommandBuffer, MockCommandBuffer]).unwrap();
}

#[test]
#[should_panic(expected = "invalid variant index")]
fn enum_from_dispatchers_invalid_variant() {
    <FallbackGpu<MockApi> as GpuState>::from_dispatchers(5, vec![MockDispatcher]);
}
