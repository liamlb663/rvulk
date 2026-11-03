use super::Handle;
use slotmap::new_key_type;

// Image Handle
use crate::core::resources::image::Image;
new_key_type! { pub struct ImageKey; }
pub type ImageHandle = Handle<ImageKey, Image>;

// Image View Handle
use crate::core::resources::image_view::ImageView;
new_key_type! { pub struct ImageViewKey; }
pub type ImageViewHandle = Handle<ImageViewKey, ImageView>;

// Buffer Handle
use crate::core::resources::buffer::Buffer;
new_key_type! { pub struct BufferKey; }
pub type BufferHandle = Handle<BufferKey, Buffer>;

// Pipeline Layout Handle
use crate::core::pipelines::layout::PipelineLayout;
new_key_type! { pub struct PipelineLayoutKey; }
pub type PipelineLayoutHandle = Handle<PipelineLayoutKey, PipelineLayout>;

// Graphics Pipeline Handle
use crate::core::pipelines::raster::GraphicsPipeline;
new_key_type! { pub struct GraphicsPipelineKey; }
pub type GraphicsPipelineHandle = Handle<GraphicsPipelineKey, GraphicsPipeline>;

// Compute Pipeline Handle
use crate::core::pipelines::compute::ComputePipeline;
new_key_type! { pub struct ComputePipelineKey; }
pub type ComputePipelineHandle = Handle<ComputePipelineKey, ComputePipeline>;

// Shader Object Handle
use crate::core::pipelines::shader_object::ShaderObject;
new_key_type! { pub struct ShaderObjectKey; }
pub type ShaderObjectHandle = Handle<ShaderObjectKey, ShaderObject>;

// Descriptor Set Layout Handle
use crate::core::resources::descriptor::layout::DescriptorSetLayout;
new_key_type! { pub struct DescriptorSetLayoutKey; }
pub type DescriptorSetLayoutHandle = Handle<DescriptorSetLayoutKey, DescriptorSetLayout>;

// Descriptor Pool Handle
use crate::core::resources::descriptor::pool::DescriptorPool;
new_key_type! { pub struct DescriptorPoolKey; }
pub type DescriptorPoolHandle = Handle<DescriptorPoolKey, DescriptorPool>;

// Descriptor Set Handle
use crate::core::resources::descriptor::set::DescriptorSet;
new_key_type! { pub struct DescriptorSetKey; }
pub type DescriptorSetHandle = Handle<DescriptorSetKey, DescriptorSet>;

// Sampler Handle
use crate::core::resources::sampler::Sampler;
new_key_type! { pub struct SamplerKey; }
pub type SamplerHandle = Handle<SamplerKey, Sampler>;

