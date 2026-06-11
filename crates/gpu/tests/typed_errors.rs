use monarch_gpu::{
    types::{ResourceError, SwapchainError},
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
    assert_error_bounds::<SwapchainError>();

    let err = SwapchainError::OutOfDate;
    assert!(matches!(err, SwapchainError::OutOfDate));
}

#[test]
fn vulkan_backend_threading_contracts_are_explicit() {
    assert_send::<VulkanCommandBuffer>();
    assert_send_sync::<VulkanResourceManager>();
    assert_send_sync::<VulkanDispatcher>();
}
