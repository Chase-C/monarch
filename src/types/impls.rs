use crate::types::{ compound_types::*, primitive_types::* };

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
