
use std::sync::Arc;

use super::*;

#[derive(Clone, Copy)]
pub struct VirtualImageDesc {
    pub extent: ImageExtent,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub image_type: ImageType,
    pub mip_levels: u32,
    pub samples: SampleCount,
}

impl VirtualImageDesc {
    pub(super) fn allocate(&self, context: &Context, name: &str, compile_extent: [u32; 2]) -> Result<ImageHandle, ImageCreateError> {
        let desc = ImageDescription {
            name: Some(name.to_string()),
            image_type: self.image_type,
            extent: self.extent.resolve_extent(compile_extent),
            mip_levels: self.mip_levels,
            samples: self.samples,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: self.usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
            format: self.format,
        };

        Image::new(context, &desc)
    }
}

#[derive(Clone, Copy)]
pub struct VirtualBufferDesc {
    pub size: u64,
    pub usage: BufferUsage,
}

impl VirtualBufferDesc {
    pub(super) fn allocate(&self, context: &Context, name: &str) -> Result<BufferHandle, BufferCreateError> {
        let desc = BufferDescription {
            name: Some(name.to_string()),
            size: self.size,
            minimum_alignment: None,
            buffer_usage: self.usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
        };

        Buffer::new(context, &desc)
    }
}

pub enum VirtualResourceDesc {
    Image(VirtualImageDesc),
    Buffer(VirtualBufferDesc),
}

pub struct PassBuilder {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
    pub output_access: Option<(SyncPoint, ImageLayout)>,
}

impl PassBuilder {
    fn new(name: impl Into<String>, kind: PassKind) -> Self {
        Self { name: name.into(), kind, reads: vec![], writes: vec![], output_access: None }
    }

    pub fn add_read(&mut self, id: ResourceId, sync: SyncPoint, layout: ImageLayout) {
        self.reads.push(ResourceAccess { resource: id, sync, layout });
    }

    pub fn add_write(&mut self, id: ResourceId, sync: SyncPoint, layout: ImageLayout) {
        self.writes.push(ResourceAccess { resource: id, sync, layout });
    }

    pub fn write_to_output(&mut self, sync: SyncPoint, layout: ImageLayout) {
        self.output_access = Some((sync, layout));
    }

    fn build<E>(self, execute: E) -> PassNode
    where E: Fn(&mut Recording, &PassResources) -> Result<(), CommandError> + Send + Sync + 'static
    {
        PassNode {
            name: self.name,
            kind: self.kind,
            reads: self.reads,
            writes: self.writes,
            output_access: self.output_access,
            execute: Box::new(execute),
        }
    }
}

pub struct FrameGraphLayout {
    pub passes: Vec<PassNode>,
    pub resources: Vec<ResourceNode>,
}

impl FrameGraphLayout {
    pub fn new() -> Self { Self { passes: vec![], resources: vec![] } }

    pub fn add_resource(
        &mut self,
        name: impl Into<String>,
        desc: VirtualResourceDesc,
        lifetime: ResourceLifetime,
    ) -> ResourceId {
        let node = ResourceNode {
            name: name.into(),
            desc,
            lifetime
        };

        self.resources.push(node);
        ResourceId(self.resources.len() - 1)
    }

    pub fn add_pass<S, E>(
        &mut self,
        name: impl Into<String>,
        kind: PassKind,
        setup: S,
        execute: E
    )
    where
        S: Fn(&mut PassBuilder),
        E: Fn(&mut Recording, &PassResources) -> Result<(), CommandError> + Send + Sync + 'static,
    {
        let mut builder = PassBuilder::new(name, kind);
        setup(&mut builder);
        let pass_node = builder.build::<E>(execute);
        self.passes.push(pass_node);
    }

    pub fn compile(self, context: Arc<Context>, compile_extent: [u32; 2]) -> Result<FrameGraph, ResourceAllocError> {
        let order = get_execution_order(&self);

        let nodes: Result<Vec<CompiledResourceNode>, ResourceAllocError> = self.resources.iter()
            .map(|node| node.compile(&context, compile_extent))
            .collect();

        let compiled_resources = CompiledResources { nodes: nodes? };
        let pass_barriers = build_pass_barriers(&self.passes, &order, &compiled_resources);
        let resources = PassResources::new(compiled_resources);

        Ok(FrameGraph {
            context: context,
            passes: self.passes,
            execute_order: order,
            resources,
            pass_barriers,
        })
    }
}

