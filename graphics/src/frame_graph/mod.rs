use crate::{context::Context, prelude::*};

mod compilation;

#[derive(Clone, Copy)]
pub struct ResourceId(usize);
#[derive(Clone, Copy)]
pub struct PassId(usize);

pub enum ImageExtent {
    Absolute([u32; 2]),
    Relative([f32; 2]),
}

pub struct VirtualImageDesc {
    pub extent: ImageExtent,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub image_type: ImageType,
    pub mip_levels: u32,
    pub samples: SampleCount,
}

pub struct VirtualBufferDesc {
    pub size: u64,
    pub usage: BufferUsage,
}

pub enum VirtualResourceDesc {
    Image(VirtualImageDesc),
    Buffer(VirtualBufferDesc),
}

pub enum ResourceLifetime {
    Transient,
    Lifetime,
}

pub struct ResourceNode {
    pub name: String,
    pub desc: VirtualResourceDesc,
    pub lifetime: ResourceLifetime,
}

pub struct ResourceAccess {
    pub resource: ResourceId,
    pub sync: SyncPoint,
    pub layout: ImageLayout,
}

pub enum PassKind { Raster, Compute, Transfer }

pub struct PassNode {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
    pub write_to_output: bool,
    pub execute: Box<dyn Fn() + Send + Sync>,
}

pub struct PassBuilder {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
    pub write_to_output: bool,
}

impl PassBuilder {
    fn new(name: impl Into<String>, kind: PassKind) -> Self {
        Self { name: name.into(), kind, reads: vec![], writes: vec![], write_to_output: false }
    }

    pub fn add_read(&mut self, id: ResourceId, sync: SyncPoint, layout: ImageLayout) {
        self.reads.push(ResourceAccess { resource: id, sync, layout });
    }

    pub fn add_write(&mut self, id: ResourceId, sync: SyncPoint, layout: ImageLayout) {
        self.writes.push(ResourceAccess { resource: id, sync, layout });
    }

    pub fn write_to_output(&mut self) {
        self.write_to_output = true;
    }

    fn build<E>(self, execute: E) -> PassNode
    where E: Fn() + Send + Sync + 'static
    {
        PassNode {
            name: self.name,
            kind: self.kind,
            reads: self.reads,
            writes: self.writes,
            write_to_output: self.write_to_output,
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
        E: Fn() + Send + Sync + 'static,
    {
        let mut builder = PassBuilder::new(name, kind);
        setup(&mut builder);
        let pass_node = builder.build::<E>(execute);
        self.passes.push(pass_node);
    }

    pub fn compile(&mut self, context: &Context) -> FrameGraph {
        let order = compilation::get_execution_order(self);
        //create transient resources + anscilary resources (sync sources, images, buffers, etc)
        //get ready to run

        FrameGraph { execute_order: order }
    }
}

pub struct FrameGraph {
    execute_order: Vec<PassId>,
}

impl FrameGraph {
}


