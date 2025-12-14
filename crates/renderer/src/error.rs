//! Error types for monarch-render operations.

use thiserror::Error;

/// Error type for material compilation operations.
#[derive(Debug, Error)]
pub enum MaterialError {
    /// Failed to compile shader source.
    #[error("Shader compilation failed: {0}")]
    ShaderCompilation(String),

    /// Failed to create graphics pipeline.
    #[error("Pipeline creation failed: {0}")]
    PipelineCreation(String),

    /// Failed to create GPU resource (buffer, bind group, etc.).
    #[error("Resource creation failed: {0}")]
    ResourceCreation(String),
}

/// Unified error type for renderer operations.
#[derive(Debug, Error)]
pub enum RenderError {
    /// Failed to initialize the graphics API.
    #[error("Initialization failed: {0}")]
    InitializationFailed(String),

    /// Failed to create the graphics device.
    #[error("Device creation failed: {0}")]
    DeviceCreationFailed(String),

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

    /// No suitable GPU device was found.
    #[error("No suitable GPU device found")]
    NoSuitableDevice,

    /// Swapchain is out of date and needs recreation.
    #[error("Swapchain out of date - recreation needed")]
    SwapchainOutOfDate,
}

impl From<Box<dyn std::error::Error>> for RenderError {
    fn from(err: Box<dyn std::error::Error>) -> Self {
        RenderError::InitializationFailed(err.to_string())
    }
}
