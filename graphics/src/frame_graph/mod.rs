use crate::{
    context::Context,
    core::resources::{
        image::{Image, ImageCreateError},
        buffer::{Buffer, BufferCreateError},
    },
    prelude::*,
};

mod compilation;
pub use compilation::*;

mod layout;
pub use layout::*;

#[derive(Debug, thiserror::Error)]
pub enum ResourceAllocError {
    #[error("Image '{name}' failed to allocate: {error}")]
    Image { name: String, error: ImageCreateError },
    #[error("Buffer '{name}' failed to allocate: {error}")]
    Buffer { name: String, error: BufferCreateError },
}

pub struct ResourceNode {
    pub name: String,
    pub desc: layout::VirtualResourceDesc,
    pub lifetime: ResourceLifetime,
}

impl ResourceNode {
    fn compile(&self, context: &Context, compile_extent: [u32; 2]) -> Result<CompiledResourceNode, ResourceAllocError> {
        let data = match self.desc {
            VirtualResourceDesc::Image(img) => {
                let handle = img.allocate(context, &self.name, compile_extent)
                    .map_err(|error| ResourceAllocError::Image { name: self.name.clone(), error })?;
                CompiledResourceData::Image { desc: img, handle }
            }
            VirtualResourceDesc::Buffer(buf) => {
                let handle = buf.allocate(context, &self.name)
                    .map_err(|error| ResourceAllocError::Buffer { name: self.name.clone(), error })?;
                CompiledResourceData::Buffer { desc: buf, handle }
            }
        };
        Ok(CompiledResourceNode { name: self.name.clone(), lifetime: self.lifetime, data })
    }
}

pub struct PassNode {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
    pub write_to_output: bool,
    pub execute: Box<dyn Fn() + Send + Sync>,
}

pub struct FrameGraph {
    passes: Vec<PassNode>,
    execute_order: Vec<PassId>,
    compiled_resources: CompiledResources,
    pass_barriers: Vec<Vec<ImageBarrier>>,
}

impl FrameGraph {
}


