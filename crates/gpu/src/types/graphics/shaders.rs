use bitflags::bitflags;
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindingType {
    Sampler,
    CombinedImageSampler,
    SampledImage,
    StorageImage,
    UniformTexelBuffer,
    StorageTexelBuffer,
    UniformBuffer,
    StorageBuffer,
    InputAttachment,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct ShaderStage: u32 {
        const Vertex   = 0x1;
        const Fragment = 0x2;
        const Compute  = 0x4;
        const Task     = 0x8;
        const Mesh     = 0x10;
        const Graphics = 0x3;
        const All      = 0x1F;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct DispatchCapabilities: u32 {
        const None     = 0x00;
        const Graphics = 0x01;
        const Compute  = 0x02;
        const Transfer = 0x04;
        const Present  = 0x08;
        const All      = 0x0F;
    }
}

impl PartialOrd for DispatchCapabilities {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DispatchCapabilities {
    fn cmp(&self, other: &Self) -> Ordering {
        let self_generality = self.bits().count_ones();
        let other_generality = other.bits().count_ones();
        self_generality.cmp(&other_generality)
    }
}