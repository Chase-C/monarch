use monarch_gpu::types::{ResourceError, SwapchainError};

fn assert_error_bounds<E: std::error::Error + Send + Sync + 'static>() {}

#[test]
fn typed_gpu_errors_are_matchable_and_thread_safe() {
    assert_error_bounds::<ResourceError>();
    assert_error_bounds::<SwapchainError>();

    let err = SwapchainError::OutOfDate;
    assert!(matches!(err, SwapchainError::OutOfDate));
}
