use std::cmp::Ordering;

use crate::types::{ compound::*, primitives::* };

impl Binding {
    pub(crate) fn get_type(&self) -> BindingType {
        match self {
            Binding::Sampler(_)              => BindingType::Sampler,
            Binding::CombinedImageSampler(_) => BindingType::CombinedImageSampler,
            Binding::SampledImage(_)         => BindingType::SampledImage,
            Binding::StorageImage(_)         => BindingType::StorageImage,
            Binding::UniformTexelBuffer(_)   => BindingType::UniformTexelBuffer,
            Binding::StorageTexelBuffer(_)   => BindingType::StorageTexelBuffer,
            Binding::UniformBuffer(_)        => BindingType::UniformBuffer,
            Binding::StorageBuffer(_)        => BindingType::StorageBuffer,
            Binding::InputAttachment(_)      => BindingType::InputAttachment,
        }
    }
}

impl PartialOrd for DispatcherDesc {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DispatcherDesc {
    fn cmp(&self, other: &Self) -> Ordering {
        let priority_order = self.priority.cmp(&other.priority);
        if priority_order != Ordering::Equal {
            priority_order
        } else {
            other.capabilities.cmp(&self.capabilities)
        }
    }
}

impl Priority {
    pub(crate) fn value(&self) -> f32 {
        match self {
            Priority::Low      => 0.2,
            Priority::Medium   => 0.8,
            Priority::High     => 1.0,
        }
    }
}

impl PartialOrd for DispatchCapabilities {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DispatchCapabilities {
    fn cmp(&self, other: &Self) -> Ordering {
        let self_generality  = self.bits().count_ones();
        let other_generality = other.bits().count_ones();
        self_generality.cmp(&other_generality)
    }
}
