use ash::vk;
use thiserror::Error;

use crate::allocate::AllocationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Buffer,
    Texture,
    Sampler,
    Shader,
    Semaphore,
    SwapchainImage,
}

impl std::fmt::Display for ResourceKind {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        let name = match self {
            Self::Buffer => "buffer",
            Self::Texture => "texture",
            Self::Sampler => "sampler",
            Self::Shader => "shader",
            Self::Semaphore => "semaphore",
            Self::SwapchainImage => "swapchain image",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Error)]
pub enum ResourceError {
    #[error("invalid or stale {kind} handle")]
    InvalidHandle { kind: ResourceKind },
    #[error("{kind} is not registered in the bindless descriptor tables")]
    UnregisteredBindlessResource { kind: ResourceKind },
    #[error("allocation failed: {0}")]
    Allocation(#[from] AllocationError),
    #[error("buffer is not mappable")]
    BufferNotMappable,
    #[error("buffer copy failed")]
    BufferCopyFailed,
    #[error("graphics pipeline missing graphics state")]
    MissingGraphicsState,
    #[error("compute pipeline missing compute shader stage")]
    MissingComputeShader,
    #[error("invalid shader descriptor: {0}")]
    ShaderDesc(#[from] crate::types::ShaderDescError),
    #[error("invalid shader bytecode: {0}")]
    ShaderBytecode(#[from] std::io::Error),
    #[error("invalid shader entry point: {0}")]
    ShaderEntryPoint(#[from] std::ffi::NulError),
    #[error("shader or pipeline creation failed: {source}")]
    ShaderCreation { source: vk::Result },
    #[error("temp allocation of {requested} bytes exceeds block size {block_size}")]
    TempAllocationTooLarge { requested: u32, block_size: u32 },
    #[error("vulkan failure: {0}")]
    Vulkan(#[from] vk::Result),
}

#[derive(Debug, Error)]
pub enum RecordError {
    #[error("this queue does not support GPU timestamps")]
    TimestampsUnsupported,
    #[error("invalid or stale {kind} handle")]
    InvalidHandle { kind: ResourceKind },
    #[error("mesh shader drawing requires VK_EXT_mesh_shader")]
    MissingMeshShaderExtension,
    #[error("render pass bounds were not provided and no swapchain is bound")]
    MissingBounds,
    #[error("render pass viewport was not provided and no swapchain is bound")]
    MissingViewport,
    #[error("render pass scissor was not provided and no swapchain is bound")]
    MissingScissor,
    #[error(
        "queue family transfer does not include this command buffer family (src {src}, dst {dst}, current {current})"
    )]
    QueueFamilyMismatch { src: u32, dst: u32, current: u32 },
    #[error("vulkan failure: {0}")]
    Vulkan(#[from] vk::Result),
}

#[derive(Debug, Error)]
pub enum SubmitError {
    #[error("batch command buffers must belong to one frame")]
    MixedFrameBatch,
    #[error("command buffer belongs to a different dispatcher")]
    ForeignCommandBuffer,
    #[error("frame was already submitted")]
    FrameAlreadySubmitted,
    #[error("at most one command buffer in a batch may bind a swapchain")]
    MultipleSwapchainsInBatch,
    #[error("swapchain failure: {0}")]
    Swapchain(#[from] SwapchainError),
    #[error("vulkan failure: {0}")]
    Vulkan(#[from] vk::Result),
}

#[derive(Debug, Error)]
pub enum SwapchainError {
    #[error("swapchain is out of date")]
    OutOfDate,
    #[error("a swapchain is already bound for this frame")]
    AlreadyBound,
    #[error("swapchain is suboptimal")]
    Suboptimal,
    #[error("surface query failed: {source}")]
    SurfaceQuery { source: vk::Result },
    #[error("invalid or stale {kind} handle")]
    InvalidHandle { kind: ResourceKind },
    #[error("vulkan failure: {0}")]
    Vulkan(#[from] vk::Result),
}

impl SwapchainError {
    /// Map a `vk::Result` from a swapchain operation to a typed error.
    ///
    /// Note: ash reports `VK_SUBOPTIMAL_KHR` as a *success* code (`Ok((_, true))`
    /// from `acquire_next_image`, `Ok(true)` from `queue_present`), so the
    /// `Suboptimal` arm here is defensive — surfacing the suboptimal flag to
    /// callers is part of the swapchain-resize work (issue 04).
    pub fn from_vk(result: vk::Result) -> Self {
        match result {
            vk::Result::ERROR_OUT_OF_DATE_KHR => Self::OutOfDate,
            vk::Result::SUBOPTIMAL_KHR => Self::Suboptimal,
            other => Self::Vulkan(other),
        }
    }

    pub fn from_present_result(result: Result<bool, vk::Result>) -> Result<(), Self> {
        match result {
            Ok(false) => Ok(()),
            Ok(true) => Err(Self::Suboptimal),
            Err(result) => Err(Self::from_vk(result)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_suboptimal_is_observable() {
        assert!(matches!(
            SwapchainError::from_present_result(Ok(true)),
            Err(SwapchainError::Suboptimal)
        ));
    }

    #[test]
    fn present_success_is_ok() {
        assert!(SwapchainError::from_present_result(Ok(false)).is_ok());
    }

    #[test]
    fn present_out_of_date_is_typed() {
        assert!(matches!(
            SwapchainError::from_present_result(Err(vk::Result::ERROR_OUT_OF_DATE_KHR)),
            Err(SwapchainError::OutOfDate)
        ));
    }
}

#[derive(Debug, Error)]
pub enum InstanceError {
    #[error("invalid application or engine name: {0}")]
    InvalidName(#[from] std::ffi::NulError),
    #[error("window handle unavailable: {0}")]
    WindowHandle(#[source] raw_window_handle::HandleError),
    #[error("required window-system extensions unavailable: {0}")]
    WindowSystemExtensions(#[source] vk::Result),
    #[error("surface query failed: {source}")]
    SurfaceQuery { source: vk::Result },
    #[error("device id {device_id} is not a valid physical device enumeration index")]
    InvalidDeviceId { device_id: crate::types::DeviceId },
    #[error("vulkan failure: {0}")]
    Vulkan(#[from] vk::Result),
}

#[derive(Error, Debug)]
pub enum DeviceCreationError {
    #[error("required device extension '{extension}' is not supported by this physical device")]
    MissingExtension { extension: String },
    #[error("multiple required device extensions are not supported: {extensions:?}")]
    MissingExtensions { extensions: Vec<String> },
    #[error("required device feature '{feature}' is not supported by this physical device")]
    MissingFeature { feature: String },
    #[error("multiple required device features are not supported: {features:?}")]
    MissingFeatures { features: Vec<String> },
    #[error("unable to assign unique queues to requested dispatchers: {requirements:?}")]
    NoViableQueueAssignment {
        requirements: Vec<crate::types::DispatchCapabilities>,
    },
    #[error("device id {device_id} is not a valid physical device enumeration index")]
    InvalidDeviceId { device_id: crate::types::DeviceId },
    #[error("descriptor buffer creation failed: {0}")]
    DescriptorBuffer(#[source] ResourceError),
    #[error("temporary allocator creation failed: {0}")]
    TempAllocator(#[source] ResourceError),
    #[error("resource creation failed: {0}")]
    Resource(#[from] ResourceError),
    #[error("vulkan device creation failed: {source}")]
    VulkanDeviceCreation { source: vk::Result },
    #[error("failed to enumerate device extensions: {source}")]
    ExtensionEnumeration { source: vk::Result },
    #[error("vulkan failure: {0}")]
    Vulkan(#[from] vk::Result),
}
