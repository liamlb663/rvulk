use slotmap::new_key_type;

use crate::prelude::*;

new_key_type! { pub struct ResourceId; }
new_key_type! { pub struct PassId; }

pub struct VirtualImageDesc {
    pub size: [u32; 2],
    pub format: ImageFormat,
    pub usage: ImageUsage,
}

pub struct VirtualBufferDesc {
    pub size: u64,
    pub usage: BufferUsage,
}

pub enum VirtualResourceDesc {
    Image(VirtualImageDesc),
    Buffer(VirtualBufferDesc),
}

pub struct ResourceNode {
    pub name: String,
    pub desc: VirtualResourceDesc,
    pub producer: Option<PassId>
}

pub enum AccessType {
    ColorAttachment,
    DepthAttachment,
    ShaderRead,
    ShaderWrite,
    TransferSrc,
    TransferDst,
}

pub struct ResourceAccess {
    pub resource: ResourceId,
    pub access: AccessType,
    pub layout: ImageLayout,
}

pub enum PassKind { Raster, Compute, Transfer }

pub struct PassNode {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
}

#[derive(Default)]
pub struct FrameGraph {
    pub passes: Arena<PassId, PassNode>,
    pub resources: Arena<ResourceId, ResourceNode>,
}

impl FrameGraph {
}

