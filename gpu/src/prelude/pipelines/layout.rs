use ash::vk;
use bitflags::bitflags;
use crate::prelude::{
    BufferHandle, DescriptorSetLayoutHandle, ImageLayout, ImageViewHandle, SamplerHandle,
};

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct DescriptorBindingFlags: u32 {
        const UPDATE_AFTER_BIND         = 1 << 0;
        const PARTIALLY_BOUND           = 1 << 1;
        const VARIABLE_DESCRIPTOR_COUNT = 1 << 2;
    }
}

impl From<DescriptorBindingFlags> for vk::DescriptorBindingFlags {
    fn from(f: DescriptorBindingFlags) -> Self {
        let mut out = vk::DescriptorBindingFlags::empty();
        if f.contains(DescriptorBindingFlags::UPDATE_AFTER_BIND)            { out |= vk::DescriptorBindingFlags::UPDATE_AFTER_BIND; }
        if f.contains(DescriptorBindingFlags::PARTIALLY_BOUND)              { out |= vk::DescriptorBindingFlags::PARTIALLY_BOUND; }
        if f.contains(DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT)    { out |= vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT; }
        out
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ShaderStages: u32 {
        const VERTEX       = 1 << 0;
        const FRAGMENT     = 1 << 1;
        const COMPUTE      = 1 << 2;
    }
}

impl From<ShaderStages> for vk::ShaderStageFlags {
    fn from(stages: ShaderStages) -> Self {
        let mut out = vk::ShaderStageFlags::empty();
        if stages.contains(ShaderStages::VERTEX) { out |= vk::ShaderStageFlags::VERTEX; }
        if stages.contains(ShaderStages::FRAGMENT) { out |= vk::ShaderStageFlags::FRAGMENT; }
        if stages.contains(ShaderStages::COMPUTE) { out |= vk::ShaderStageFlags::COMPUTE; }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DescriptorType {
    Sampler,
    CombinedImageSampler,
    SampledImage,
    StorageImage,
    UniformBuffer,
    StorageBuffer,
    UniformBufferDynamic,
    StorageBufferDynamic,
}

impl From<DescriptorType> for vk::DescriptorType {
    fn from(ty: DescriptorType) -> Self {
        match ty {
            DescriptorType::Sampler                => vk::DescriptorType::SAMPLER,
            DescriptorType::CombinedImageSampler   => vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            DescriptorType::SampledImage           => vk::DescriptorType::SAMPLED_IMAGE,
            DescriptorType::StorageImage           => vk::DescriptorType::STORAGE_IMAGE,
            DescriptorType::UniformBuffer          => vk::DescriptorType::UNIFORM_BUFFER,
            DescriptorType::StorageBuffer          => vk::DescriptorType::STORAGE_BUFFER,
            DescriptorType::UniformBufferDynamic   => vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC,
            DescriptorType::StorageBufferDynamic   => vk::DescriptorType::STORAGE_BUFFER_DYNAMIC,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DescriptorBinding {
    pub binding: u32,
    pub descriptor_type: DescriptorType,
    pub count: u32,
    pub stages: ShaderStages,
    pub flags: DescriptorBindingFlags,
}

impl DescriptorBinding {
    #[must_use]
    pub fn new(binding: u32, descriptor_type: DescriptorType, stages: ShaderStages) -> Self {
        Self { binding, descriptor_type, count: 1, stages, flags: DescriptorBindingFlags::empty() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PushConstantRange {
    pub stages: ShaderStages,
    pub offset: u32,
    pub size: u32,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PipelineLayoutInfo {
    pub set_layouts: Vec<DescriptorSetLayoutHandle>,
    pub push_constants: Vec<PushConstantRange>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptorPoolSize {
    pub descriptor_type: DescriptorType,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptorPoolInfo {
    pub max_sets: u32,
    pub pool_sizes: Vec<DescriptorPoolSize>,
    pub allow_individual_free: bool,
    pub update_after_bind: bool,
    pub name: Option<String>,
}

pub enum DescriptorWrite {
    UniformBuffer        { binding: u32, array_element: u32, buffer: BufferHandle, offset: u64, range: u64 },
    StorageBuffer        { binding: u32, array_element: u32, buffer: BufferHandle, offset: u64, range: u64 },
    UniformBufferDynamic { binding: u32, array_element: u32, buffer: BufferHandle, offset: u64, range: u64 },
    StorageBufferDynamic { binding: u32, array_element: u32, buffer: BufferHandle, offset: u64, range: u64 },
    SampledImage         { binding: u32, array_element: u32, view: ImageViewHandle, layout: ImageLayout },
    StorageImage         { binding: u32, array_element: u32, view: ImageViewHandle, layout: ImageLayout },
    Sampler              { binding: u32, array_element: u32, sampler: SamplerHandle },
    CombinedImageSampler { binding: u32, array_element: u32, sampler: SamplerHandle, view: ImageViewHandle, layout: ImageLayout },
}

