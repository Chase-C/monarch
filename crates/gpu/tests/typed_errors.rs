use monarch_gpu::{
    types::{PipelineType, ResourceError, ShaderDesc, ShaderDescError, SwapchainError},
    vulkan::{
        command_buffer::VulkanCommandBuffer, dispatcher::VulkanDispatcher, resource_manager::VulkanResourceManager,
    },
};

fn assert_error_bounds<E: std::error::Error + Send + Sync + 'static>() {}
fn assert_send<T: Send>() {}
fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn typed_gpu_errors_are_matchable_and_thread_safe() {
    assert_error_bounds::<ResourceError>();
    assert_error_bounds::<ShaderDescError>();
    assert_error_bounds::<SwapchainError>();

    let err = SwapchainError::OutOfDate;
    assert!(matches!(err, SwapchainError::OutOfDate));
}

#[test]
fn shader_validation_errors_are_typed() {
    let desc = ShaderDesc {
        pipeline_type: PipelineType::Graphics,
        ..Default::default()
    };

    assert!(matches!(
        desc.validate(),
        Err(ShaderDescError::MissingRequiredStage { .. })
    ));
}

#[test]
fn vulkan_backend_threading_contracts_are_explicit() {
    assert_send::<VulkanCommandBuffer>();
    assert_send_sync::<VulkanResourceManager>();
    assert_send_sync::<VulkanDispatcher>();
}
