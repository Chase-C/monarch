//! Error types for monarch-renderer operations.

use thiserror::Error;

/// Error type for material operations.
#[derive(Debug, Error)]
pub enum MaterialError {
    /// Failed to create graphics pipeline.
    #[error("Pipeline creation failed: {0}")]
    PipelineCreation(String),

    /// Failed to create GPU resource (buffer, texture, etc.).
    #[error("Resource creation failed: {0}")]
    ResourceCreation(String),
}

/// Unified error type for renderer operations.
#[derive(Debug, Error)]
pub enum RenderError {
    /// Failed to create or recreate the swapchain.
    #[error("Swapchain creation failed: {0}")]
    SwapchainCreationFailed(String),

    /// Failed to begin a new frame.
    #[error("Frame begin failed: {0}")]
    FrameBeginFailed(String),

    /// Failed to begin or end a render pass.
    #[error("Render pass failed: {0}")]
    RenderPassFailed(String),

    /// Failed to record a draw command.
    #[error("Draw failed: {0}")]
    DrawFailed(String),

    /// Failed to submit frame commands.
    #[error("Submission failed: {0}")]
    SubmissionFailed(String),

    /// Swapchain is out of date and needs recreation.
    #[error("Swapchain out of date - recreation needed")]
    SwapchainOutOfDate,
}
