use ash::vk;
use bitflags::bitflags;

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ShaderStages: u32 {
        const VERTEX       = 0x00000001;
        const FRAGMENT     = 0x00000010;
        const COMPUTE      = 0x00000020;
        const ALL_GRAPHICS = 0x0000001F;
        const ALL          = 0x7FFFFFFF;
    }
}

impl From<ShaderStages> for vk::ShaderStageFlags {
    fn from(stages: ShaderStages) -> Self {
        vk::ShaderStageFlags::from_raw(stages.bits())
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
    InputAttachment,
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
            DescriptorType::InputAttachment        => vk::DescriptorType::INPUT_ATTACHMENT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptorBinding {
    pub binding: u32,
    pub descriptor_type: DescriptorType,
    pub count: u32,
    pub stages: ShaderStages,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptorSetLayoutInfo {
    pub bindings: Vec<DescriptorBinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushConstantRange {
    pub stages: ShaderStages,
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineLayoutInfo {
    pub set_layouts: Vec<DescriptorSetLayoutInfo>,
    pub push_constants: Vec<PushConstantRange>,
    pub name: Option<String>,
}

