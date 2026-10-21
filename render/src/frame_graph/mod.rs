use std::sync::Arc;

use gpu::{
    context::Context,
    core::{
        commands::{buffer::CommandError, recording::Recording},
        pipelines::layout::PipelineLayoutError,
        resources::{
            buffer::{Buffer, BufferCreateError},
            descriptor::{pool::DescriptorPoolError, set::DescriptorSetError},
            image::{Image, ImageCreateError},
            image_view::{ImageView, ImageViewCreateInfo, ImageViewError},
            sampler::SamplerError,
        },
    },
    prelude::*,
};

mod compilation;
pub use compilation::*;

mod layout;
pub use layout::*;

#[derive(Clone, Copy)]
pub struct ResourceId(pub(crate) usize);
#[derive(Clone, Copy)]
pub struct PassId(pub(crate) usize);

#[derive(Clone, Copy)]
pub enum ImageExtent {
    Absolute([u32; 2]),
    Relative([f32; 2]),
}

impl ImageExtent {
    #[must_use]
    pub fn resolve_extent(self, compile_extent: [u32; 2]) -> [u32; 3] {
        match self {
            ImageExtent::Absolute(x) => [x[0], x[1], 1],
            ImageExtent::Relative(x) => {
                let width = compile_extent[0] as f32 * x[0];
                let height = compile_extent[1] as f32 * x[1];

                [width.ceil() as u32, height.ceil() as u32, 1]
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum ResourceLifetime {
    Transient,
    Lifetime,
}

#[derive(Clone, Copy)]
pub struct ResourceAccess {
    pub resource: ResourceId,
    pub sync: SyncPoint,
    pub layout: ImageLayout,
}

pub enum PassKind { Raster, Compute, Transfer }

#[derive(Debug, thiserror::Error)]
pub enum ResourceAllocError {
    #[error("Image '{name}' failed to allocate: {error}")]
    Image { name: String, error: ImageCreateError },
    #[error("Buffer '{name}' failed to allocate: {error}")]
    Buffer { name: String, error: BufferCreateError },
    #[error("Image view for '{name}' failed to create: {error}")]
    ImageView { name: String, error: ImageViewError },
    #[error("Sampler for '{name}' failed to create: {error}")]
    Sampler { name: String, error: SamplerError },
    #[error("Graph descriptor pool failed to create: {error}")]
    DescriptorPool { error: DescriptorPoolError },
    #[error("Graph descriptor layout failed to create: {error}")]
    DescriptorLayout { error: PipelineLayoutError },
    #[error("Descriptor set for '{name}' failed to create: {error}")]
    DescriptorSet { name: String, error: DescriptorSetError },
    #[error("Frame graph has no output pass")]
    NoOutputPass,
    #[error("Descriptor for '{name}' could not be written: {error}")]
    DescriptorWrite { name: String, error: ArenaError },
}

#[derive(Debug, thiserror::Error)]
pub enum PassError {
    #[error(transparent)]
    Command(#[from] CommandError),
    #[error("Frame graph resource {id} does not exist")]
    InvalidResource { id: usize },
    #[error("Frame graph resource {id} is not an image")]
    NotAnImage { id: usize },
    #[error("Frame graph resource {id} is not a buffer")]
    NotABuffer { id: usize },
    #[error("Frame graph output accessed outside of FrameGraph::execute")]
    NoFrameOutput,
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
                let view = ImageView::new(handle, context, &ImageViewCreateInfo {
                    name_override: None,
                    image_type_override: None,
                    base_mip: 0,
                    mip_count: None,
                    base_layer: 0,
                    layer_count: None,
                }).map_err(|error| ResourceAllocError::ImageView { name: self.name.clone(), error })?;
                let resolved = img.extent.resolve_extent(compile_extent);
                CompiledResourceData::Image(GraphImage {
                    desc: img,
                    image: handle,
                    view,
                    extent: [resolved[0], resolved[1]],
                    sampled: None,
                    storage_set: None,
                })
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

pub type PassExecuteFn = Box<dyn Fn(&mut Recording, &PassResources) -> Result<(), PassError> + Send + Sync>;

pub struct PassNode {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
    pub output_access: Option<(SyncPoint, ImageLayout)>,
    pub execute: PassExecuteFn,
}

pub struct FrameGraph {
    context: Arc<Context>,
    passes: Vec<PassNode>,
    execute_order: Vec<PassId>,
    resources: PassResources,
    pass_barriers: Vec<Vec<ImageBarrier>>,
    descriptors: GraphDescriptors,
}

impl FrameGraph {
    pub fn recreate(&mut self, new_extent: [u32; 2]) -> Result<(), ResourceAllocError> {
        for node in &mut self.resources.compiled.nodes {
            if let CompiledResourceData::Image(img) = node.data {
                let _ = self.context.resources.image_views.destroy(img.view);
                let _ = self.context.resources.images.destroy(img.image);

                let new_image = img.desc.allocate(&self.context, &node.name, new_extent)
                    .map_err(|error| ResourceAllocError::Image { name: node.name.clone(), error })?;
                let new_view = ImageView::new(new_image, &self.context, &ImageViewCreateInfo {
                    name_override:       None,
                    image_type_override: None,
                    base_mip:    0,
                    mip_count:   None,
                    base_layer:  0,
                    layer_count: None,
                }).map_err(|error| ResourceAllocError::ImageView { name: node.name.clone(), error })?;

                let resolved = img.desc.extent.resolve_extent(new_extent);
                let new_image_data = GraphImage {
                    desc:        img.desc,
                    image:       new_image,
                    view:        new_view,
                    extent:      [resolved[0], resolved[1]],
                    sampled:     img.sampled,
                    storage_set: img.storage_set,
                };
                write_image_descriptors(&self.context, &node.name, &new_image_data)?;
                node.data = CompiledResourceData::Image(new_image_data);
            }
        }

        self.pass_barriers = build_pass_barriers(&self.passes, &self.execute_order, &self.resources.compiled);

        Ok(())
    }

    pub fn execute(&mut self, cmd: &mut Recording, acquired: &AcquiredImage) -> Result<(), PassError> {
        self.resources.set_output(acquired.image, acquired.view, acquired.extent);

        let mut output_state = (acquired.sync.acquire_syncpoint, ImageLayout::Undefined);

        for (i, &pass_id) in self.execute_order.iter().enumerate() {
            let pass = &self.passes[pass_id.0];

            if !self.pass_barriers[i].is_empty() {
                cmd.pipeline_barrier(&self.pass_barriers[i])?;
            }

            if let Some((dst_sync, dst_layout)) = pass.output_access {
                let (src_sync, src_layout) = output_state;
                cmd.pipeline_barrier(&[ImageBarrier {
                    image: acquired.image,
                    aspect: Aspect::Color,
                    old_layout: src_layout,
                    new_layout: dst_layout,
                    src_stage: src_sync.stage,
                    src_access: src_sync.access,
                    dst_stage: dst_sync.stage,
                    dst_access: dst_sync.access,
                    base_mip: 0,
                    mip_count: 1,
                    base_layer: 0,
                    layer_count: 1,
                }])?;
                output_state = (dst_sync, dst_layout);
            }

            (pass.execute)(cmd, &self.resources)?;
        }

        let (src_sync, src_layout) = output_state;
        cmd.pipeline_barrier(&[ImageBarrier {
            image: acquired.image,
            aspect: Aspect::Color,
            old_layout: src_layout,
            new_layout: acquired.sync.desired_layout,
            src_stage: src_sync.stage,
            src_access: src_sync.access,
            dst_stage: acquired.sync.desired_syncpoint.stage,
            dst_access: acquired.sync.desired_syncpoint.access,
            base_mip: 0,
            mip_count: 1,
            base_layer: 0,
            layer_count: 1,
        }])?;

        Ok(())
    }
}

impl Drop for FrameGraph {
    fn drop(&mut self) {
        for node in &self.resources.compiled.nodes {
            match node.data {
                CompiledResourceData::Image(img) => {
                    let _ = self.context.resources.image_views.destroy(img.view);
                    let _ = self.context.resources.images.destroy(img.image);
                    if let Some(sampled) = img.sampled {
                        let _ = self.context.resources.descriptor_sets.destroy(sampled.set);
                        let _ = self.context.resources.samplers.destroy(sampled.sampler);
                    }
                    if let Some(set) = img.storage_set {
                        let _ = self.context.resources.descriptor_sets.destroy(set);
                    }
                }
                CompiledResourceData::Buffer { handle, .. } => {
                    let _ = self.context.resources.buffers.destroy(handle);
                }
            }
        }

        self.descriptors.destroy(&self.context);
    }
}

