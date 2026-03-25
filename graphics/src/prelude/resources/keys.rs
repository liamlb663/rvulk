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

// Shader Object Handle
use crate::core::pipelines::shader_object::ShaderObject;
new_key_type! { pub struct ShaderObjectKey; }
pub type ShaderObjectHandle = Handle<ShaderObjectKey, ShaderObject>;

