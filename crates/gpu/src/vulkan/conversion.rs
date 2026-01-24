use ash::vk;

use crate::types;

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
        let mut flags = types::ImageUsage::empty();

        if usage.contains(vk::ImageUsageFlags::SAMPLED) {
            flags |= types::ImageUsage::Sampled;
        }
        if usage.contains(vk::ImageUsageFlags::STORAGE) {
            flags |= types::ImageUsage::Storage;
        }
        if usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
            flags |= types::ImageUsage::ColorAttachment;
        }
        if usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT) {
            flags |= types::ImageUsage::DepthStencilAttachment;
        }
        if usage.contains(vk::ImageUsageFlags::TRANSFER_SRC) {
            flags |= types::ImageUsage::TransferSrc;
        }
        if usage.contains(vk::ImageUsageFlags::TRANSFER_DST) {
            flags |= types::ImageUsage::TransferDst;
        }

        flags
    }
}

impl From<types::ImageUsage> for vk::ImageUsageFlags {
    fn from(usage: types::ImageUsage) -> Self {
        let mut flags = vk::ImageUsageFlags::empty();

        if usage.contains(types::ImageUsage::ColorAttachment) {
            flags |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
        }
        if usage.contains(types::ImageUsage::DepthStencilAttachment) {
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

        flags
    }
}

impl From<types::BufferUsage> for vk::BufferUsageFlags {
    fn from(usage: types::BufferUsage) -> Self {
        let mut flags = vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;

        if usage.contains(types::BufferUsage::Storage) {
            flags |= vk::BufferUsageFlags::STORAGE_BUFFER;
        }
        if usage.contains(types::BufferUsage::Index) {
            flags |= vk::BufferUsageFlags::INDEX_BUFFER;
        }
        if usage.contains(types::BufferUsage::TransferSrc) {
            flags |= vk::BufferUsageFlags::TRANSFER_SRC;
        }
        if usage.contains(types::BufferUsage::TransferDst) {
            flags |= vk::BufferUsageFlags::TRANSFER_DST;
        }
        if usage.contains(types::BufferUsage::Indirect) {
            flags |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        }
        if usage.contains(types::BufferUsage::AccelStructStorage) {
            flags |= vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR;
        }
        if usage.contains(types::BufferUsage::AccelStructInput) {
            flags |= vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;
        }
        if usage.contains(types::BufferUsage::ShaderBindingTable) {
            flags |= vk::BufferUsageFlags::SHADER_BINDING_TABLE_KHR;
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

impl From<types::MipmapMode> for vk::SamplerMipmapMode {
    fn from(mipmap_mode: types::MipmapMode) -> Self {
        match mipmap_mode {
            types::MipmapMode::Nearest => vk::SamplerMipmapMode::NEAREST,
            types::MipmapMode::Linear => vk::SamplerMipmapMode::LINEAR,
        }
    }
}

impl From<types::BorderColor> for vk::BorderColor {
    fn from(border_color: types::BorderColor) -> Self {
        match border_color {
            types::BorderColor::TransparentBlack => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
            types::BorderColor::OpaqueBlack => vk::BorderColor::FLOAT_OPAQUE_BLACK,
            types::BorderColor::OpaqueWhite => vk::BorderColor::FLOAT_OPAQUE_WHITE,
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

impl From<types::DispatchCapabilities> for vk::QueueFlags {
    fn from(capabilities: types::DispatchCapabilities) -> Self {
        let mut flags = vk::QueueFlags::empty();

        if capabilities.contains(types::DispatchCapabilities::Graphics) {
            flags |= vk::QueueFlags::GRAPHICS | vk::QueueFlags::TRANSFER;
        }
        if capabilities.contains(types::DispatchCapabilities::Compute) {
            flags |= vk::QueueFlags::COMPUTE;
        }
        if capabilities.contains(types::DispatchCapabilities::Transfer) {
            flags |= vk::QueueFlags::TRANSFER;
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
        if queue_flags.contains(vk::QueueFlags::TRANSFER) {
            capabilities |= types::DispatchCapabilities::Transfer
        }

        capabilities
    }
}

impl From<types::PipelineStage> for vk::PipelineStageFlags2 {
    fn from(stage: types::PipelineStage) -> Self {
        let mut flags = vk::PipelineStageFlags2::empty();

        if stage.contains(types::PipelineStage::Transfer) {
            flags |= vk::PipelineStageFlags2::TRANSFER;
        }
        if stage.contains(types::PipelineStage::Indirect) {
            flags |= vk::PipelineStageFlags2::DRAW_INDIRECT;
        }
        if stage.contains(types::PipelineStage::ComputeShader) {
            flags |= vk::PipelineStageFlags2::COMPUTE_SHADER;
        }
        if stage.contains(types::PipelineStage::TaskShader) {
            flags |= vk::PipelineStageFlags2::TASK_SHADER_EXT;
        }
        if stage.contains(types::PipelineStage::MeshShader) {
            flags |= vk::PipelineStageFlags2::MESH_SHADER_EXT
        }
        if stage.contains(types::PipelineStage::VertexInput) {
            flags |= vk::PipelineStageFlags2::VERTEX_INPUT;
        }
        if stage.contains(types::PipelineStage::VertexShader) {
            flags |= vk::PipelineStageFlags2::VERTEX_SHADER;
        }
        if stage.contains(types::PipelineStage::FragmentShader) {
            flags |= vk::PipelineStageFlags2::FRAGMENT_SHADER;
        }
        if stage.contains(types::PipelineStage::FragmentTests) {
            flags |= vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS;
        }
        if stage.contains(types::PipelineStage::ColorOut) {
            flags |= vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
        }
        if stage.contains(types::PipelineStage::RayTracing) {
            flags |= vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR;
        }
        if stage.contains(types::PipelineStage::AccelerationStruct) {
            flags |= vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR;
        }
        if stage.contains(types::PipelineStage::Host) {
            flags |= vk::PipelineStageFlags2::HOST;
        }
        if stage.contains(types::PipelineStage::AllCommands) {
            flags |= vk::PipelineStageFlags2::ALL_COMMANDS;
        }
        if stage.contains(types::PipelineStage::AllGraphics) {
            flags |= vk::PipelineStageFlags2::ALL_GRAPHICS;
        }

        flags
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

pub fn build_access_flags(
    stage: types::PipelineStage,
    access: types::MemoryAccess,
) -> vk::AccessFlags2 {
    let mut flags = vk::AccessFlags2::empty();

    if access == types::MemoryAccess::None {
        flags = vk::AccessFlags2::NONE;
    } else if access == types::MemoryAccess::Read {
        if stage.intersects(types::PipelineStage::AllShaders) {
            flags |= vk::AccessFlags2::SHADER_READ;
        }
        if stage.intersects(types::PipelineStage::VertexInput | types::PipelineStage::VertexShader) {
            flags |= vk::AccessFlags2::INDEX_READ;
        }
        if stage.contains(types::PipelineStage::Indirect) {
            flags |= vk::AccessFlags2::INDIRECT_COMMAND_READ;
        }
        if stage.contains(types::PipelineStage::Transfer) {
            flags |= vk::AccessFlags2::TRANSFER_READ;
        }
        if stage.contains(types::PipelineStage::ColorOut) {
            flags |= vk::AccessFlags2::COLOR_ATTACHMENT_READ;
        }
        if stage.contains(types::PipelineStage::Host) {
            flags |= vk::AccessFlags2::HOST_READ;
        }
        if stage.contains(types::PipelineStage::FragmentTests) {
            flags |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ;
        }
        if stage.contains(types::PipelineStage::AccelerationStruct) {
            flags |= vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR;
        }
    } else {
        if stage.intersects(types::PipelineStage::AllShaders) {
            flags |= vk::AccessFlags2::SHADER_WRITE | vk::AccessFlags2::SHADER_READ;
        }
        if stage.contains(types::PipelineStage::Transfer) {
            flags |= vk::AccessFlags2::TRANSFER_WRITE;
        }
        if stage.contains(types::PipelineStage::ColorOut) {
            flags |= vk::AccessFlags2::COLOR_ATTACHMENT_WRITE | vk::AccessFlags2::COLOR_ATTACHMENT_READ;
        }
        if stage.contains(types::PipelineStage::Host) {
            flags |= vk::AccessFlags2::HOST_WRITE;
        }
        if stage.contains(types::PipelineStage::FragmentTests) {
            flags |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ;
        }
        if stage.contains(types::PipelineStage::AccelerationStruct) {
            flags |= vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR | vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR;
        }
    }

    flags
}

pub fn build_image_access_and_layout(
    layout: types::ImageLayout,
) -> (vk::AccessFlags2, vk::ImageLayout) {
    match layout {
        types::ImageLayout::Undefined => (
            vk::AccessFlags2::NONE,
            vk::ImageLayout::UNDEFINED,
        ),
        types::ImageLayout::General => (
            vk::AccessFlags2::SHADER_READ | vk::AccessFlags2::SHADER_WRITE,
            vk::ImageLayout::GENERAL,
        ),
        types::ImageLayout::ColorAttachment => (
            vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        ),
        types::ImageLayout::DepthStencilAttachment => (
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ 
                | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
            vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        ),
        types::ImageLayout::DepthStencilReadOnly => (
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
            vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
        ),
        types::ImageLayout::ShaderReadOnly => (
            vk::AccessFlags2::SHADER_READ,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        ),
        types::ImageLayout::TransferSrc => (
            vk::AccessFlags2::TRANSFER_READ,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        ),
        types::ImageLayout::TransferDst => (
            vk::AccessFlags2::TRANSFER_WRITE,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        ),
        types::ImageLayout::Present => (
            vk::AccessFlags2::NONE,
            vk::ImageLayout::PRESENT_SRC_KHR,
        ),
    }
}
