use ash::vk;

use crate::device::DeviceType;

use super::super::types;

impl From<vk::Extent2D> for types::Extent2D {
    fn from(extent: vk::Extent2D) -> Self {
        Self {
            width:  extent.width,
            height: extent.height,
        }
    }
}

impl From<types::Extent2D> for vk::Extent2D {
    fn from(extent: types::Extent2D) -> Self {
        Self {
            width:  extent.width,
            height: extent.height,
        }
    }
}

impl From<vk::Extent3D> for types::Extent3D {
    fn from(extent: vk::Extent3D) -> Self {
        Self {
            width:  extent.width,
            height: extent.height,
            depth:  extent.depth,
        }
    }
}

impl From<types::Extent3D> for vk::Extent3D {
    fn from(extent: types::Extent3D) -> Self {
        Self {
            width:  extent.width,
            height: extent.height,
            depth:  extent.depth,
        }
    }
}

impl From<vk::PhysicalDeviceType> for DeviceType {
    fn from(device_type: vk::PhysicalDeviceType) -> Self {
        match device_type {
            vk::PhysicalDeviceType::OTHER          => DeviceType::Unknown,
            vk::PhysicalDeviceType::DISCRETE_GPU   => DeviceType::Discrete,
            vk::PhysicalDeviceType::INTEGRATED_GPU => DeviceType::Integrated,
            vk::PhysicalDeviceType::VIRTUAL_GPU    => DeviceType::Virtual,
            vk::PhysicalDeviceType::CPU            => DeviceType::CPU,
            _                                      => DeviceType::Unknown,
        }
    }
}

impl From<types::LoadOp> for vk::AttachmentLoadOp {
    fn from(load_op: types::LoadOp) -> Self {
        match load_op {
            types::LoadOp::Clear    => vk::AttachmentLoadOp::CLEAR,
            types::LoadOp::Load     => vk::AttachmentLoadOp::LOAD,
            types::LoadOp::DontCare => vk::AttachmentLoadOp::DONT_CARE,
        }
    }
}

impl From<types::StoreOp> for vk::AttachmentStoreOp {
    fn from(store_op: types::StoreOp) -> Self {
        match store_op {
            types::StoreOp::Store    => vk::AttachmentStoreOp::STORE,
            types::StoreOp::DontCare => vk::AttachmentStoreOp::DONT_CARE,
        }
    }
}

impl From<types::TextureLayout> for vk::ImageLayout {
    fn from(texture_layout: types::TextureLayout) -> Self {
        match texture_layout {
            types::TextureLayout::Undefined    => vk::ImageLayout::UNDEFINED,
            types::TextureLayout::RenderTarget => vk::ImageLayout::PRESENT_SRC_KHR,
            types::TextureLayout::DepthStencil => vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        }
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
            types::PresentMode::Immediate   => vk::PresentModeKHR::IMMEDIATE,
            types::PresentMode::Mailbox     => vk::PresentModeKHR::MAILBOX,
            types::PresentMode::Fifo        => vk::PresentModeKHR::FIFO,
            types::PresentMode::FifoRelaxed => vk::PresentModeKHR::FIFO_RELAXED,
        }
    }
}

impl From<vk::PresentModeKHR> for types::PresentMode {
    fn from(present_mode: vk::PresentModeKHR) -> Self {
        match present_mode {
            vk::PresentModeKHR::IMMEDIATE    => types::PresentMode::Immediate,
            vk::PresentModeKHR::MAILBOX      => types::PresentMode::Mailbox,
            vk::PresentModeKHR::FIFO         => types::PresentMode::Fifo,
            vk::PresentModeKHR::FIFO_RELAXED => types::PresentMode::FifoRelaxed,
            _                                => types::PresentMode::Fifo,
        }
    }
}

impl From<types::ImageFormat> for vk::Format {
    fn from(format: types::ImageFormat) -> Self {
        match format {
            types::ImageFormat::R8G8B8A8Unorm     => vk::Format::R8G8B8A8_UNORM,
            types::ImageFormat::R8G8B8A8Srgb      => vk::Format::R8G8B8A8_SRGB,
            types::ImageFormat::R32G32B32A32Float => vk::Format::R32G32B32A32_SFLOAT,
            types::ImageFormat::R32G32B32Float    => vk::Format::R32G32B32_SFLOAT,
            types::ImageFormat::R32G32Float       => vk::Format::R32G32_SFLOAT,
            types::ImageFormat::R32Float          => vk::Format::R32_SFLOAT,
            types::ImageFormat::D32Float          => vk::Format::D32_SFLOAT,
            types::ImageFormat::D24UnormS8Uint    => vk::Format::D24_UNORM_S8_UINT,
            types::ImageFormat::D32FloatS8Uint    => vk::Format::D32_SFLOAT_S8_UINT,
            _                                     => vk::Format::UNDEFINED,
        }
    }
}

impl From<vk::Format> for types::ImageFormat {
    fn from(format: vk::Format) -> Self {
        match format {
            vk::Format::R8G8B8A8_UNORM      => types::ImageFormat::R8G8B8A8Unorm,
            vk::Format::R8G8B8A8_SRGB       => types::ImageFormat::R8G8B8A8Srgb,
            vk::Format::R32G32B32A32_SFLOAT => types::ImageFormat::R32G32B32A32Float,
            vk::Format::R32G32B32_SFLOAT    => types::ImageFormat::R32G32B32Float,
            vk::Format::R32G32_SFLOAT       => types::ImageFormat::R32G32Float,
            vk::Format::R32_SFLOAT          => types::ImageFormat::R32Float,
            vk::Format::D32_SFLOAT          => types::ImageFormat::D32Float,
            vk::Format::D24_UNORM_S8_UINT   => types::ImageFormat::D24UnormS8Uint,
            vk::Format::D32_SFLOAT_S8_UINT  => types::ImageFormat::D32FloatS8Uint,
            _                               => types::ImageFormat::Undefined,
        }
    }
}

impl From<types::Filter> for vk::Filter {
    fn from(filter: types::Filter) -> Self {
        match filter {
            types::Filter::Nearest => vk::Filter::NEAREST,
            types::Filter::Linear  => vk::Filter::LINEAR,
        }
    }
}

impl From<types::CompareOp> for vk::CompareOp {
    fn from(compare_op: types::CompareOp) -> Self {
        match compare_op {
            types::CompareOp::Never          => vk::CompareOp::NEVER,
            types::CompareOp::Less           => vk::CompareOp::LESS,
            types::CompareOp::Equal          => vk::CompareOp::EQUAL,
            types::CompareOp::LessOrEqual    => vk::CompareOp::LESS_OR_EQUAL,
            types::CompareOp::Greater        => vk::CompareOp::GREATER,
            types::CompareOp::NotEqual       => vk::CompareOp::NOT_EQUAL,
            types::CompareOp::GreaterOrEqual => vk::CompareOp::GREATER_OR_EQUAL,
            types::CompareOp::Always         => vk::CompareOp::ALWAYS,
        }
    }
}

impl From<types::WrapMode> for vk::SamplerAddressMode {
    fn from(wrap_mode: types::WrapMode) -> Self {
        match wrap_mode {
            types::WrapMode::Repeat              => vk::SamplerAddressMode::REPEAT,
            types::WrapMode::MirroredRepeat      => vk::SamplerAddressMode::MIRRORED_REPEAT,
            types::WrapMode::ClampToEdge         => vk::SamplerAddressMode::CLAMP_TO_EDGE,
            types::WrapMode::MirroredClampToEdge => vk::SamplerAddressMode::MIRROR_CLAMP_TO_EDGE,
            types::WrapMode::ClampToBorder       => vk::SamplerAddressMode::CLAMP_TO_BORDER,
        }
    }
}
