use ash::vk;
use ash::vk::Handle as VkHandle;

use crate::types;

pub(crate) struct VkBarrierDependency {
    pub(crate) stage_mask: vk::PipelineStageFlags2,
    pub(crate) access_mask: vk::AccessFlags2,
    pub(crate) image_layout: vk::ImageLayout,
}

impl From<vk::Extent2D> for types::Extent2D<u32> {
    fn from(extent: vk::Extent2D) -> Self {
        Self {
            width: extent.width,
            height: extent.height,
        }
    }
}

impl From<types::Extent2D<u32>> for vk::Extent2D {
    fn from(extent: types::Extent2D<u32>) -> Self {
        Self {
            width: extent.width,
            height: extent.height,
        }
    }
}

impl From<types::Extent2D<u32>> for vk::Rect2D {
    fn from(extent: types::Extent2D<u32>) -> Self {
        Self {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: vk::Extent2D {
                width: extent.width,
                height: extent.height,
            },
        }
    }
}

impl From<vk::Extent3D> for types::Extent3D<u32> {
    fn from(extent: vk::Extent3D) -> Self {
        Self {
            width: extent.width,
            height: extent.height,
            depth: extent.depth,
        }
    }
}

impl From<types::Extent3D<u32>> for vk::Extent3D {
    fn from(extent: types::Extent3D<u32>) -> Self {
        Self {
            width: extent.width,
            height: extent.height,
            depth: extent.depth,
        }
    }
}

impl From<types::Rect2D<i32, u32>> for vk::Rect2D {
    fn from(rect: types::Rect2D<i32, u32>) -> Self {
        Self {
            offset: vk::Offset2D {
                x: rect.offset.x,
                y: rect.offset.y,
            },
            extent: vk::Extent2D {
                width: rect.extent.width,
                height: rect.extent.height,
            },
        }
    }
}

impl From<vk::PhysicalDeviceType> for types::DeviceType {
    fn from(device_type: vk::PhysicalDeviceType) -> Self {
        match device_type {
            vk::PhysicalDeviceType::OTHER => types::DeviceType::Unknown,
            vk::PhysicalDeviceType::DISCRETE_GPU => types::DeviceType::Discrete,
            vk::PhysicalDeviceType::INTEGRATED_GPU => types::DeviceType::Integrated,
            vk::PhysicalDeviceType::VIRTUAL_GPU => types::DeviceType::Virtual,
            vk::PhysicalDeviceType::CPU => types::DeviceType::CPU,
            _ => types::DeviceType::Unknown,
        }
    }
}

impl From<types::LoadOp> for vk::AttachmentLoadOp {
    fn from(load_op: types::LoadOp) -> Self {
        match load_op {
            types::LoadOp::Clear => vk::AttachmentLoadOp::CLEAR,
            types::LoadOp::Load => vk::AttachmentLoadOp::LOAD,
            types::LoadOp::DontCare => vk::AttachmentLoadOp::DONT_CARE,
        }
    }
}

impl From<types::StoreOp> for vk::AttachmentStoreOp {
    fn from(store_op: types::StoreOp) -> Self {
        match store_op {
            types::StoreOp::Store => vk::AttachmentStoreOp::STORE,
            types::StoreOp::DontCare => vk::AttachmentStoreOp::DONT_CARE,
        }
    }
}

impl From<types::TextureLayout> for vk::ImageLayout {
    fn from(texture_layout: types::TextureLayout) -> Self {
        match texture_layout {
            types::TextureLayout::Undefined => vk::ImageLayout::UNDEFINED,
            types::TextureLayout::RenderTarget => vk::ImageLayout::PRESENT_SRC_KHR,
            types::TextureLayout::DepthStencil => vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        }
    }
}

impl From<vk::ImageUsageFlags> for types::ImageUsage {
    fn from(usage: vk::ImageUsageFlags) -> Self {
        let mut flags = types::ImageUsage::Empty;

        if usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
            flags |= types::ImageUsage::Color;
        }

        if usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT) {
            flags |= types::ImageUsage::DepthStencil;
        }

        if usage.contains(vk::ImageUsageFlags::SAMPLED) {
            flags |= types::ImageUsage::Sampled;
        }

        if usage.contains(vk::ImageUsageFlags::STORAGE) {
            flags |= types::ImageUsage::Storage;
        }

        if usage.contains(vk::ImageUsageFlags::TRANSFER_SRC) {
            flags |= types::ImageUsage::TransferSrc;
        }

        if usage.contains(vk::ImageUsageFlags::TRANSFER_DST) {
            flags |= types::ImageUsage::TransferDst;
        }

        if usage.contains(vk::ImageUsageFlags::TRANSIENT_ATTACHMENT) {
            flags |= types::ImageUsage::Transient;
        }

        if usage.contains(vk::ImageUsageFlags::INPUT_ATTACHMENT) {
            flags |= types::ImageUsage::Input;
        }

        flags
    }
}

impl From<types::ImageUsage> for vk::ImageUsageFlags {
    fn from(usage: types::ImageUsage) -> Self {
        let mut flags = vk::ImageUsageFlags::empty();

        if usage.contains(types::ImageUsage::Color) {
            flags |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
        }

        if usage.contains(types::ImageUsage::DepthStencil) {
            flags |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        }

        if usage.contains(types::ImageUsage::Sampled) {
            flags |= vk::ImageUsageFlags::SAMPLED;
        }

        if usage.contains(types::ImageUsage::Storage) {
            flags |= vk::ImageUsageFlags::STORAGE;
        }

        if usage.contains(types::ImageUsage::TransferSrc) {
            flags |= vk::ImageUsageFlags::TRANSFER_SRC;
        }

        if usage.contains(types::ImageUsage::TransferDst) {
            flags |= vk::ImageUsageFlags::TRANSFER_DST;
        }

        if usage.contains(types::ImageUsage::Transient) {
            flags |= vk::ImageUsageFlags::TRANSIENT_ATTACHMENT;
        }

        if usage.contains(types::ImageUsage::Input) {
            flags |= vk::ImageUsageFlags::INPUT_ATTACHMENT;
        }

        flags
    }
}

impl From<types::BufferUsage> for vk::BufferUsageFlags {
    fn from(usage: types::BufferUsage) -> Self {
        let mut flags = vk::BufferUsageFlags::empty();

        if usage.contains(types::BufferUsage::Vertex) {
            flags |= vk::BufferUsageFlags::VERTEX_BUFFER;
        }

        if usage.contains(types::BufferUsage::Index) {
            flags |= vk::BufferUsageFlags::INDEX_BUFFER;
        }

        if usage.contains(types::BufferUsage::Uniform) {
            flags |= vk::BufferUsageFlags::UNIFORM_BUFFER;
        }

        if usage.contains(types::BufferUsage::Storage) {
            flags |= vk::BufferUsageFlags::STORAGE_BUFFER;
        }

        if usage.contains(types::BufferUsage::TransferSrc) {
            flags |= vk::BufferUsageFlags::TRANSFER_SRC;
        }

        if usage.contains(types::BufferUsage::TransferDst) {
            flags |= vk::BufferUsageFlags::TRANSFER_DST;
        }

        flags
    }
}

impl From<types::PresentMode> for vk::PresentModeKHR {
    fn from(present_mode: types::PresentMode) -> Self {
        match present_mode {
            types::PresentMode::Immediate => vk::PresentModeKHR::IMMEDIATE,
            types::PresentMode::Mailbox => vk::PresentModeKHR::MAILBOX,
            types::PresentMode::Fifo => vk::PresentModeKHR::FIFO,
            types::PresentMode::FifoRelaxed => vk::PresentModeKHR::FIFO_RELAXED,
        }
    }
}

impl From<vk::PresentModeKHR> for types::PresentMode {
    fn from(present_mode: vk::PresentModeKHR) -> Self {
        match present_mode {
            vk::PresentModeKHR::IMMEDIATE => types::PresentMode::Immediate,
            vk::PresentModeKHR::MAILBOX => types::PresentMode::Mailbox,
            vk::PresentModeKHR::FIFO => types::PresentMode::Fifo,
            vk::PresentModeKHR::FIFO_RELAXED => types::PresentMode::FifoRelaxed,
            _ => types::PresentMode::Fifo,
        }
    }
}

impl From<types::ImageFormat> for vk::Format {
    fn from(format: types::ImageFormat) -> Self {
        match format {
            types::ImageFormat::R8G8B8A8Unorm => vk::Format::R8G8B8A8_UNORM,
            types::ImageFormat::R8G8B8A8SRGB => vk::Format::R8G8B8A8_SRGB,
            types::ImageFormat::B8G8R8A8Unorm => vk::Format::B8G8R8A8_UNORM,
            types::ImageFormat::B8G8R8A8SRGB => vk::Format::B8G8R8A8_SRGB,
            types::ImageFormat::R32G32B32A32Float => vk::Format::R32G32B32A32_SFLOAT,
            types::ImageFormat::R32G32B32Float => vk::Format::R32G32B32_SFLOAT,
            types::ImageFormat::R32G32Float => vk::Format::R32G32_SFLOAT,
            types::ImageFormat::R32Float => vk::Format::R32_SFLOAT,
            types::ImageFormat::D32Float => vk::Format::D32_SFLOAT,
            types::ImageFormat::D24UnormS8Uint => vk::Format::D24_UNORM_S8_UINT,
            types::ImageFormat::D32FloatS8Uint => vk::Format::D32_SFLOAT_S8_UINT,
            _ => vk::Format::UNDEFINED,
        }
    }
}

impl From<vk::Format> for types::ImageFormat {
    fn from(format: vk::Format) -> Self {
        match format {
            vk::Format::R8G8B8A8_UNORM => types::ImageFormat::R8G8B8A8Unorm,
            vk::Format::R8G8B8A8_SRGB => types::ImageFormat::R8G8B8A8SRGB,
            vk::Format::B8G8R8A8_UNORM => types::ImageFormat::B8G8R8A8Unorm,
            vk::Format::B8G8R8A8_SRGB => types::ImageFormat::B8G8R8A8SRGB,
            vk::Format::R32G32B32A32_SFLOAT => types::ImageFormat::R32G32B32A32Float,
            vk::Format::R32G32B32_SFLOAT => types::ImageFormat::R32G32B32Float,
            vk::Format::R32G32_SFLOAT => types::ImageFormat::R32G32Float,
            vk::Format::R32_SFLOAT => types::ImageFormat::R32Float,
            vk::Format::D32_SFLOAT => types::ImageFormat::D32Float,
            vk::Format::D24_UNORM_S8_UINT => types::ImageFormat::D24UnormS8Uint,
            vk::Format::D32_SFLOAT_S8_UINT => types::ImageFormat::D32FloatS8Uint,
            _ => types::ImageFormat::Undefined,
        }
    }
}

impl From<types::Filter> for vk::Filter {
    fn from(filter: types::Filter) -> Self {
        match filter {
            types::Filter::Nearest => vk::Filter::NEAREST,
            types::Filter::Linear => vk::Filter::LINEAR,
        }
    }
}

impl From<types::CompareOp> for vk::CompareOp {
    fn from(compare_op: types::CompareOp) -> Self {
        match compare_op {
            types::CompareOp::Never => vk::CompareOp::NEVER,
            types::CompareOp::Less => vk::CompareOp::LESS,
            types::CompareOp::Equal => vk::CompareOp::EQUAL,
            types::CompareOp::LessOrEqual => vk::CompareOp::LESS_OR_EQUAL,
            types::CompareOp::Greater => vk::CompareOp::GREATER,
            types::CompareOp::NotEqual => vk::CompareOp::NOT_EQUAL,
            types::CompareOp::GreaterOrEqual => vk::CompareOp::GREATER_OR_EQUAL,
            types::CompareOp::Always => vk::CompareOp::ALWAYS,
        }
    }
}

impl From<types::WrapMode> for vk::SamplerAddressMode {
    fn from(wrap_mode: types::WrapMode) -> Self {
        match wrap_mode {
            types::WrapMode::Repeat => vk::SamplerAddressMode::REPEAT,
            types::WrapMode::MirroredRepeat => vk::SamplerAddressMode::MIRRORED_REPEAT,
            types::WrapMode::ClampToEdge => vk::SamplerAddressMode::CLAMP_TO_EDGE,
            types::WrapMode::MirroredClampToEdge => vk::SamplerAddressMode::MIRROR_CLAMP_TO_EDGE,
            types::WrapMode::ClampToBorder => vk::SamplerAddressMode::CLAMP_TO_BORDER,
        }
    }
}

impl From<types::InputRate> for vk::VertexInputRate {
    fn from(input_rate: types::InputRate) -> Self {
        match input_rate {
            types::InputRate::Vertex => vk::VertexInputRate::VERTEX,
            types::InputRate::Instance => vk::VertexInputRate::INSTANCE,
        }
    }
}

impl From<types::PrimitiveTopology> for vk::PrimitiveTopology {
    fn from(topology: types::PrimitiveTopology) -> Self {
        match topology {
            types::PrimitiveTopology::PointList => vk::PrimitiveTopology::POINT_LIST,
            types::PrimitiveTopology::LineList => vk::PrimitiveTopology::LINE_LIST,
            types::PrimitiveTopology::LineStrip => vk::PrimitiveTopology::LINE_STRIP,
            types::PrimitiveTopology::TriangleList => vk::PrimitiveTopology::TRIANGLE_LIST,
            types::PrimitiveTopology::TriangleStrip => vk::PrimitiveTopology::TRIANGLE_STRIP,
            types::PrimitiveTopology::TriangleFan => vk::PrimitiveTopology::TRIANGLE_FAN,
        }
    }
}

impl From<types::FrontFace> for vk::FrontFace {
    fn from(front_face: types::FrontFace) -> Self {
        match front_face {
            types::FrontFace::Clockwise => vk::FrontFace::CLOCKWISE,
            types::FrontFace::CounterClockwise => vk::FrontFace::COUNTER_CLOCKWISE,
        }
    }
}

impl From<types::PolygonMode> for vk::PolygonMode {
    fn from(polygon_mode: types::PolygonMode) -> Self {
        match polygon_mode {
            types::PolygonMode::Fill => vk::PolygonMode::FILL,
            types::PolygonMode::Line => vk::PolygonMode::LINE,
            types::PolygonMode::Point => vk::PolygonMode::POINT,
        }
    }
}

impl From<types::StencilOp> for vk::StencilOp {
    fn from(stencil_op: types::StencilOp) -> Self {
        match stencil_op {
            types::StencilOp::Keep => vk::StencilOp::KEEP,
            types::StencilOp::Zero => vk::StencilOp::ZERO,
            types::StencilOp::Replace => vk::StencilOp::REPLACE,
            types::StencilOp::IncrementAndClamp => vk::StencilOp::INCREMENT_AND_CLAMP,
            types::StencilOp::DecrementAndClamp => vk::StencilOp::DECREMENT_AND_CLAMP,
            types::StencilOp::Invert => vk::StencilOp::INVERT,
            types::StencilOp::IncrementAndWrap => vk::StencilOp::INCREMENT_AND_WRAP,
            types::StencilOp::DecrementAndWrap => vk::StencilOp::DECREMENT_AND_WRAP,
        }
    }
}

impl From<types::StencilOpDesc> for vk::StencilOpState {
    fn from(stencil_op_desc: types::StencilOpDesc) -> Self {
        Self {
            fail_op: stencil_op_desc.fail.into(),
            pass_op: stencil_op_desc.pass.into(),
            depth_fail_op: stencil_op_desc.depth_fail.into(),
            compare_op: stencil_op_desc.compare.into(),
            compare_mask: stencil_op_desc.compare_mask,
            write_mask: stencil_op_desc.write_mask,
            reference: stencil_op_desc.reference,
        }
    }
}

impl From<types::BlendFactor> for vk::BlendFactor {
    fn from(blend_factor: types::BlendFactor) -> Self {
        match blend_factor {
            types::BlendFactor::Zero => vk::BlendFactor::ZERO,
            types::BlendFactor::One => vk::BlendFactor::ONE,
            types::BlendFactor::SrcColor => vk::BlendFactor::SRC_COLOR,
            types::BlendFactor::OneMinusSrcColor => vk::BlendFactor::ONE_MINUS_SRC_COLOR,
            types::BlendFactor::DstColor => vk::BlendFactor::DST_COLOR,
            types::BlendFactor::OneMinusDstColor => vk::BlendFactor::ONE_MINUS_DST_COLOR,
            types::BlendFactor::SrcAlpha => vk::BlendFactor::SRC_ALPHA,
            types::BlendFactor::OneMinusSrcAlpha => vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            types::BlendFactor::DstAlpha => vk::BlendFactor::DST_ALPHA,
            types::BlendFactor::OneMinusDstAlpha => vk::BlendFactor::ONE_MINUS_DST_ALPHA,
            types::BlendFactor::ConstantColor => vk::BlendFactor::CONSTANT_COLOR,
            types::BlendFactor::OneMinusConstantColor => vk::BlendFactor::ONE_MINUS_CONSTANT_COLOR,
            types::BlendFactor::ConstantAlpha => vk::BlendFactor::CONSTANT_ALPHA,
            types::BlendFactor::OneMinusConstantAlpha => vk::BlendFactor::ONE_MINUS_CONSTANT_ALPHA,
            types::BlendFactor::SrcAlphaSaturate => vk::BlendFactor::SRC_ALPHA_SATURATE,
            types::BlendFactor::Src1Color => vk::BlendFactor::SRC1_COLOR,
            types::BlendFactor::OneMinusSrc1Color => vk::BlendFactor::ONE_MINUS_SRC1_COLOR,
            types::BlendFactor::Src1Alpha => vk::BlendFactor::SRC1_ALPHA,
            types::BlendFactor::OneMinusSrc1Alpha => vk::BlendFactor::ONE_MINUS_SRC1_ALPHA,
        }
    }
}

impl From<types::BlendOp> for vk::BlendOp {
    fn from(blend_op: types::BlendOp) -> Self {
        match blend_op {
            types::BlendOp::Add => vk::BlendOp::ADD,
            types::BlendOp::Subtract => vk::BlendOp::SUBTRACT,
            types::BlendOp::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
            types::BlendOp::Min => vk::BlendOp::MIN,
            types::BlendOp::Max => vk::BlendOp::MAX,
        }
    }
}

impl From<types::LogicOp> for vk::LogicOp {
    fn from(logic_op: types::LogicOp) -> Self {
        match logic_op {
            types::LogicOp::Clear => vk::LogicOp::CLEAR,
            types::LogicOp::And => vk::LogicOp::AND,
            types::LogicOp::AndReverse => vk::LogicOp::AND_REVERSE,
            types::LogicOp::Copy => vk::LogicOp::COPY,
            types::LogicOp::AndInverted => vk::LogicOp::AND_INVERTED,
            types::LogicOp::NoOp => vk::LogicOp::NO_OP,
            types::LogicOp::Xor => vk::LogicOp::XOR,
            types::LogicOp::Or => vk::LogicOp::OR,
            types::LogicOp::Nor => vk::LogicOp::NOR,
            types::LogicOp::Equivalent => vk::LogicOp::EQUIVALENT,
            types::LogicOp::Invert => vk::LogicOp::INVERT,
            types::LogicOp::OrReverse => vk::LogicOp::OR_REVERSE,
            types::LogicOp::CopyInverted => vk::LogicOp::COPY_INVERTED,
            types::LogicOp::OrInverted => vk::LogicOp::OR_INVERTED,
            types::LogicOp::Nand => vk::LogicOp::NAND,
            types::LogicOp::Set => vk::LogicOp::SET,
        }
    }
}

impl From<types::BindingType> for vk::DescriptorType {
    fn from(binding_type: types::BindingType) -> Self {
        match binding_type {
            types::BindingType::Sampler => vk::DescriptorType::SAMPLER,
            types::BindingType::CombinedImageSampler => vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            types::BindingType::SampledImage => vk::DescriptorType::SAMPLED_IMAGE,
            types::BindingType::StorageImage => vk::DescriptorType::STORAGE_IMAGE,
            types::BindingType::UniformTexelBuffer => vk::DescriptorType::UNIFORM_TEXEL_BUFFER,
            types::BindingType::StorageTexelBuffer => vk::DescriptorType::STORAGE_TEXEL_BUFFER,
            types::BindingType::UniformBuffer => vk::DescriptorType::UNIFORM_BUFFER,
            types::BindingType::StorageBuffer => vk::DescriptorType::STORAGE_BUFFER,
            types::BindingType::InputAttachment => vk::DescriptorType::INPUT_ATTACHMENT,
        }
    }
}

// AIDEV-NOTE: This conversion must handle all shader stage types defined in types::ShaderStage.
// Missing a stage here will result in zero/empty flags being passed to Vulkan, causing validation
// errors like "stage is zero" when creating pipelines.
impl From<types::ShaderStage> for vk::ShaderStageFlags {
    fn from(shader_stage: types::ShaderStage) -> Self {
        let mut flags = vk::ShaderStageFlags::empty();

        if shader_stage.contains(types::ShaderStage::Vertex) {
            flags |= vk::ShaderStageFlags::VERTEX;
        }

        if shader_stage.contains(types::ShaderStage::Fragment) {
            flags |= vk::ShaderStageFlags::FRAGMENT;
        }

        if shader_stage.contains(types::ShaderStage::Compute) {
            flags |= vk::ShaderStageFlags::COMPUTE;
        }

        if shader_stage.contains(types::ShaderStage::Task) {
            flags |= vk::ShaderStageFlags::TASK_EXT;
        }

        if shader_stage.contains(types::ShaderStage::Mesh) {
            flags |= vk::ShaderStageFlags::MESH_EXT;
        }

        flags
    }
}

impl From<types::Viewport> for vk::Viewport {
    fn from(viewport: types::Viewport) -> Self {
        Self {
            x: viewport.bounds.offset.x,
            y: viewport.bounds.offset.y,
            width: viewport.bounds.extent.width,
            height: viewport.bounds.extent.height,
            min_depth: viewport.min_depth,
            max_depth: viewport.max_depth,
        }
    }
}

// impl From<types::DispatcherDesc> for FrameType {
//     fn from(desc: types::DispatcherDesc) -> Self {
//         Self {
//             capabilities: desc.capabilities,
//             priority:     desc.priority,
//         }
//     }
// }

impl From<types::DispatchCapabilities> for vk::QueueFlags {
    fn from(capabilities: types::DispatchCapabilities) -> Self {
        let mut flags = vk::QueueFlags::empty();

        if capabilities.contains(types::DispatchCapabilities::Graphics) {
            flags |= vk::QueueFlags::GRAPHICS | vk::QueueFlags::TRANSFER;
        }

        if capabilities.contains(types::DispatchCapabilities::Compute) {
            flags |= vk::QueueFlags::COMPUTE;
        }

        flags
    }
}

impl From<vk::QueueFlags> for types::DispatchCapabilities {
    fn from(queue_flags: vk::QueueFlags) -> Self {
        let mut capabilities = types::DispatchCapabilities::empty();

        if queue_flags.contains(vk::QueueFlags::GRAPHICS) {
            capabilities |= types::DispatchCapabilities::Graphics;
        }

        if queue_flags.contains(vk::QueueFlags::COMPUTE) {
            capabilities |= types::DispatchCapabilities::Compute;
        }

        capabilities
    }
}

impl From<types::BarrierDependency> for VkBarrierDependency {
    fn from(dependency: types::BarrierDependency) -> Self {
        match dependency {
            types::BarrierDependency::None => Self {
                stage_mask: vk::PipelineStageFlags2::empty(),
                access_mask: vk::AccessFlags2::empty(),
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            // TODO: Waiting on next ash release for VK_EXT_device_generated_commands
            types::BarrierDependency::ReadCommandBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::empty(),
                access_mask: vk::AccessFlags2::empty(),
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadIndirectBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::DRAW_INDIRECT,
                access_mask: vk::AccessFlags2::INDIRECT_COMMAND_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadIndexBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::VERTEX_INPUT,
                access_mask: vk::AccessFlags2::INDEX_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadVertexBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::VERTEX_INPUT,
                access_mask: vk::AccessFlags2::VERTEX_ATTRIBUTE_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadVertexShaderUniformBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::VERTEX_SHADER,
                access_mask: vk::AccessFlags2::UNIFORM_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadVertexShaderSampledImageOrTexelUniform => Self {
                stage_mask: vk::PipelineStageFlags2::VERTEX_SHADER,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadVertexShader => Self {
                stage_mask: vk::PipelineStageFlags2::VERTEX_SHADER,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::ReadFragmentShaderUniformBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access_mask: vk::AccessFlags2::UNIFORM_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadFragmentShaderSampledImageOrTexelUniform => Self {
                stage_mask: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadFragmentShaderColorInputAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access_mask: vk::AccessFlags2::INPUT_ATTACHMENT_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadFragmentShaderDepthStencilInputAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access_mask: vk::AccessFlags2::INPUT_ATTACHMENT_READ,
                image_layout: vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadFragmentShader => Self {
                stage_mask: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::ReadComputeShaderUniformBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::COMPUTE_SHADER,
                access_mask: vk::AccessFlags2::UNIFORM_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadComputeShaderSampledImageOrTexelUniform => Self {
                stage_mask: vk::PipelineStageFlags2::COMPUTE_SHADER,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadComputeShader => Self {
                stage_mask: vk::PipelineStageFlags2::COMPUTE_SHADER,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::ReadTaskShaderUniformBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::TASK_SHADER_EXT,
                access_mask: vk::AccessFlags2::UNIFORM_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadTaskShaderSampledImageOrTexelUniform => Self {
                stage_mask: vk::PipelineStageFlags2::TASK_SHADER_EXT,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadTaskShader => Self {
                stage_mask: vk::PipelineStageFlags2::TASK_SHADER_EXT,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::ReadMeshShaderUniformBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::MESH_SHADER_EXT,
                access_mask: vk::AccessFlags2::UNIFORM_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadMeshShaderSampledImageOrTexelUniform => Self {
                stage_mask: vk::PipelineStageFlags2::MESH_SHADER_EXT,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadMeshShader => Self {
                stage_mask: vk::PipelineStageFlags2::MESH_SHADER_EXT,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::ReadShaderUniformBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
                access_mask: vk::AccessFlags2::UNIFORM_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadShaderUniformBufferOrVertexBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
                access_mask: vk::AccessFlags2::UNIFORM_READ | vk::AccessFlags2::VERTEX_ATTRIBUTE_READ,
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::ReadShaderSampledImageOrTexelUniform => Self {
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::ReadShader => Self {
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
                access_mask: vk::AccessFlags2::SHADER_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::ReadColorAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access_mask: vk::AccessFlags2::COLOR_ATTACHMENT_READ,
                image_layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::ReadColorAttachmentAdvancedBlending => Self {
                stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access_mask: vk::AccessFlags2::COLOR_ATTACHMENT_READ_NONCOHERENT_EXT,
                image_layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::ReadDepthStencilAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access_mask: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
                image_layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::ReadTransfer => Self {
                stage_mask: vk::PipelineStageFlags2::TRANSFER,
                access_mask: vk::AccessFlags2::TRANSFER_READ,
                image_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            },
            types::BarrierDependency::ReadHost => Self {
                stage_mask: vk::PipelineStageFlags2::HOST,
                access_mask: vk::AccessFlags2::HOST_READ,
                image_layout: vk::ImageLayout::GENERAL,
            },
            // TODO: Waiting on next ash release for VK_EXT_device_generated_commands
            types::BarrierDependency::WriteCommandBuffer => Self {
                stage_mask: vk::PipelineStageFlags2::empty(),
                access_mask: vk::AccessFlags2::empty(),
                image_layout: vk::ImageLayout::UNDEFINED,
            },
            types::BarrierDependency::WriteVertexShader => Self {
                stage_mask: vk::PipelineStageFlags2::VERTEX_SHADER,
                access_mask: vk::AccessFlags2::SHADER_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteTaskShader => Self {
                stage_mask: vk::PipelineStageFlags2::TASK_SHADER_EXT,
                access_mask: vk::AccessFlags2::SHADER_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteMeshShader => Self {
                stage_mask: vk::PipelineStageFlags2::MESH_SHADER_EXT,
                access_mask: vk::AccessFlags2::SHADER_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteFragmentShader => Self {
                stage_mask: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access_mask: vk::AccessFlags2::SHADER_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteComputeShader => Self {
                stage_mask: vk::PipelineStageFlags2::COMPUTE_SHADER,
                access_mask: vk::AccessFlags2::SHADER_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteAnyShader => Self {
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
                access_mask: vk::AccessFlags2::SHADER_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteColorAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access_mask: vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                image_layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::WriteDepthStencilAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access_mask: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                image_layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::WriteDepthAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access_mask: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE
                    | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
                image_layout: vk::ImageLayout::DEPTH_ATTACHMENT_STENCIL_READ_ONLY_OPTIMAL,
            },
            types::BarrierDependency::WriteStencilAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access_mask: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE
                    | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
                image_layout: vk::ImageLayout::DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::WriteTransfer => Self {
                stage_mask: vk::PipelineStageFlags2::TRANSFER,
                access_mask: vk::AccessFlags2::TRANSFER_WRITE,
                image_layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            },
            types::BarrierDependency::WriteHost => Self {
                stage_mask: vk::PipelineStageFlags2::HOST,
                access_mask: vk::AccessFlags2::HOST_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
            types::BarrierDependency::WriteHostPreinitialized => Self {
                stage_mask: vk::PipelineStageFlags2::HOST,
                access_mask: vk::AccessFlags2::HOST_WRITE,
                image_layout: vk::ImageLayout::PREINITIALIZED,
            },
            types::BarrierDependency::ReadWriteColorAttachment => Self {
                stage_mask: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access_mask: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                image_layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            },
            types::BarrierDependency::Present => Self {
                stage_mask: vk::PipelineStageFlags2::empty(),
                access_mask: vk::AccessFlags2::empty(),
                image_layout: vk::ImageLayout::PRESENT_SRC_KHR,
            },
            types::BarrierDependency::General => Self {
                stage_mask: vk::PipelineStageFlags2::ALL_COMMANDS,
                access_mask: vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
                image_layout: vk::ImageLayout::GENERAL,
            },
        }
    }
}

impl From<types::ImageAspect> for vk::ImageAspectFlags {
    fn from(aspect_mask: types::ImageAspect) -> Self {
        let mut flags = vk::ImageAspectFlags::empty();

        if aspect_mask.contains(types::ImageAspect::Color) {
            flags |= vk::ImageAspectFlags::COLOR;
        }

        if aspect_mask.contains(types::ImageAspect::Depth) {
            flags |= vk::ImageAspectFlags::DEPTH;
        }

        if aspect_mask.contains(types::ImageAspect::Stencil) {
            flags |= vk::ImageAspectFlags::STENCIL;
        }

        if aspect_mask.contains(types::ImageAspect::Metadata) {
            flags |= vk::ImageAspectFlags::METADATA;
        }

        flags
    }
}

impl From<types::ImageSubresourceRange> for vk::ImageSubresourceRange {
    fn from(subresource_range: types::ImageSubresourceRange) -> Self {
        let mut range = Self::default().aspect_mask(subresource_range.aspect_mask.into());

        if let Some(mip_range) = subresource_range.mip_range {
            range = range
                .base_mip_level(mip_range.first as u32)
                .level_count(mip_range.length as u32);
        } else {
            range = range.base_mip_level(0).level_count(vk::REMAINING_MIP_LEVELS);
        }

        if let Some(layer_range) = subresource_range.layer_range {
            range = range
                .base_array_layer(layer_range.first as u32)
                .layer_count(layer_range.length as u32);
        } else {
            range = range.base_array_layer(0).layer_count(vk::REMAINING_ARRAY_LAYERS);
        }

        range
    }
}

// Handle conversions for new zero-cost handle architecture

// Buffer conversions
impl From<types::Handle<types::Buffer>> for vk::Buffer {
    #[inline(always)]
    fn from(handle: types::Handle<types::Buffer>) -> Self {
        VkHandle::from_raw(handle.data())
    }
}

// Texture conversions - primary conversion to ImageView
impl From<types::Handle<types::Texture>> for vk::ImageView {
    #[inline(always)]
    fn from(handle: types::Handle<types::Texture>) -> Self {
        VkHandle::from_raw(handle.data()[0])
    }
}

// Additional texture conversion for Image access
impl From<types::Handle<types::Texture>> for vk::Image {
    #[inline(always)]
    fn from(handle: types::Handle<types::Texture>) -> Self {
        VkHandle::from_raw(handle.data()[1])
    }
}

// BindGroup conversions - primary conversion to DescriptorSet
impl From<types::Handle<types::BindGroup>> for vk::DescriptorSet {
    #[inline(always)]
    fn from(handle: types::Handle<types::BindGroup>) -> Self {
        VkHandle::from_raw(handle.data()[0])
    }
}

// Additional BindGroup conversion for DescriptorPool access
impl From<types::Handle<types::BindGroup>> for vk::DescriptorPool {
    #[inline(always)]
    fn from(handle: types::Handle<types::BindGroup>) -> Self {
        VkHandle::from_raw(handle.data()[1])
    }
}

// Shader conversions - primary conversion to Pipeline
impl From<types::Handle<types::Shader>> for vk::Pipeline {
    #[inline(always)]
    fn from(handle: types::Handle<types::Shader>) -> Self {
        VkHandle::from_raw(handle.data()[0])
    }
}

// Additional Shader conversion for PipelineLayout access
impl From<types::Handle<types::Shader>> for vk::PipelineLayout {
    #[inline(always)]
    fn from(handle: types::Handle<types::Shader>) -> Self {
        VkHandle::from_raw(handle.data()[1])
    }
}

// Semaphore conversions
impl From<types::Handle<types::Semaphore>> for vk::Semaphore {
    #[inline(always)]
    fn from(handle: types::Handle<types::Semaphore>) -> Self {
        VkHandle::from_raw(handle.data())
    }
}

// BindGroupLayout conversions
impl From<types::Handle<types::BindGroupLayout>> for vk::DescriptorSetLayout {
    #[inline(always)]
    fn from(handle: types::Handle<types::BindGroupLayout>) -> Self {
        VkHandle::from_raw(handle.data())
    }
}
