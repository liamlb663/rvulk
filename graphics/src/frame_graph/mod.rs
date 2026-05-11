use crate::{
    context::Context,
    core::{commands::{buffer::CommandError, recording::Recording}, resources::{
        buffer::{Buffer, BufferCreateError}, image::{Image, ImageCreateError}
    }},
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
    pub desc: VirtualResourceDesc,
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
    pub execute: Box<dyn Fn(&mut Recording, &PassResources) + Send + Sync>,
}

pub struct FrameGraph {
    passes: Vec<PassNode>,
    execute_order: Vec<PassId>,
    resources: PassResources,
    pass_barriers: Vec<Vec<ImageBarrier>>,
}

impl FrameGraph {
    pub fn execute(&mut self, cmd: &mut Recording, output_image: ImageHandle) -> Result<(), CommandError> {
        self.resources.set_output_image(output_image);

        for (i, &pass_id) in self.execute_order.iter().enumerate() {
            let pass = &self.passes[pass_id.0];

            if !self.pass_barriers[i].is_empty() {
                cmd.pipeline_barrier(&self.pass_barriers[i])?;
            }

            (pass.execute)(cmd, &self.resources);
        }

        Ok(())
    }
}


