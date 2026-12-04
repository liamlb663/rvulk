use ash::vk;
use bitflags::bitflags;

use super::images::{ImageLayout, Aspect};
use super::resources::ImageHandle;

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct PipelineStages: u64 {
        const NONE                    = 0;
        const TOP_OF_PIPE             = 1 << 0;
        const DRAW_INDIRECT           = 1 << 1;
        const VERTEX_INPUT            = 1 << 2;
        const VERTEX_SHADER           = 1 << 3;
        const FRAGMENT_SHADER         = 1 << 4;
        const EARLY_FRAGMENT_TESTS    = 1 << 5;
        const LATE_FRAGMENT_TESTS     = 1 << 6;
        const COLOR_ATTACHMENT_OUTPUT = 1 << 7;
        const COMPUTE_SHADER          = 1 << 8;
        const TRANSFER                = 1 << 9;
        const BOTTOM_OF_PIPE          = 1 << 10;
        const ALL_GRAPHICS            = 1 << 11;
        const ALL_COMMANDS            = 1 << 12;
    }
}

impl From<PipelineStages> for vk::PipelineStageFlags2 {
    fn from(s: PipelineStages) -> Self {
        let mut out = vk::PipelineStageFlags2::empty();
        if s.contains(PipelineStages::TOP_OF_PIPE)             { out |= vk::PipelineStageFlags2::TOP_OF_PIPE; }
        if s.contains(PipelineStages::DRAW_INDIRECT)           { out |= vk::PipelineStageFlags2::DRAW_INDIRECT; }
        if s.contains(PipelineStages::VERTEX_INPUT)            { out |= vk::PipelineStageFlags2::VERTEX_INPUT; }
        if s.contains(PipelineStages::VERTEX_SHADER)           { out |= vk::PipelineStageFlags2::VERTEX_SHADER; }
        if s.contains(PipelineStages::FRAGMENT_SHADER)         { out |= vk::PipelineStageFlags2::FRAGMENT_SHADER; }
        if s.contains(PipelineStages::EARLY_FRAGMENT_TESTS)    { out |= vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS; }
        if s.contains(PipelineStages::LATE_FRAGMENT_TESTS)     { out |= vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS; }
        if s.contains(PipelineStages::COLOR_ATTACHMENT_OUTPUT) { out |= vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT; }
        if s.contains(PipelineStages::COMPUTE_SHADER)          { out |= vk::PipelineStageFlags2::COMPUTE_SHADER; }
        if s.contains(PipelineStages::TRANSFER)                { out |= vk::PipelineStageFlags2::ALL_TRANSFER; }
        if s.contains(PipelineStages::BOTTOM_OF_PIPE)          { out |= vk::PipelineStageFlags2::BOTTOM_OF_PIPE; }
        if s.contains(PipelineStages::ALL_GRAPHICS)            { out |= vk::PipelineStageFlags2::ALL_GRAPHICS; }
        if s.contains(PipelineStages::ALL_COMMANDS)            { out |= vk::PipelineStageFlags2::ALL_COMMANDS; }
        out
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct AccessFlags: u64 {
        const NONE                   = 0;
        const INDIRECT_COMMAND_READ  = 1 << 0;
        const INDEX_READ             = 1 << 1;
        const VERTEX_ATTRIBUTE_READ  = 1 << 2;
        const UNIFORM_READ           = 1 << 3;
        const SHADER_READ            = 1 << 5;
        const SHADER_WRITE           = 1 << 6;
        const COLOR_ATTACHMENT_READ  = 1 << 7;
        const COLOR_ATTACHMENT_WRITE = 1 << 8;
        const DEPTH_STENCIL_READ     = 1 << 9;
        const DEPTH_STENCIL_WRITE    = 1 << 10;
        const TRANSFER_READ          = 1 << 11;
        const TRANSFER_WRITE         = 1 << 12;
        const MEMORY_READ            = 1 << 13;
        const MEMORY_WRITE           = 1 << 14;
    }
}

impl From<AccessFlags> for vk::AccessFlags2 {
    fn from(a: AccessFlags) -> Self {
        let mut out = vk::AccessFlags2::empty();
        if a.contains(AccessFlags::INDIRECT_COMMAND_READ)  { out |= vk::AccessFlags2::INDIRECT_COMMAND_READ; }
        if a.contains(AccessFlags::INDEX_READ)             { out |= vk::AccessFlags2::INDEX_READ; }
        if a.contains(AccessFlags::VERTEX_ATTRIBUTE_READ)  { out |= vk::AccessFlags2::VERTEX_ATTRIBUTE_READ; }
        if a.contains(AccessFlags::UNIFORM_READ)           { out |= vk::AccessFlags2::UNIFORM_READ; }
        if a.contains(AccessFlags::SHADER_READ)            { out |= vk::AccessFlags2::SHADER_READ; }
        if a.contains(AccessFlags::SHADER_WRITE)           { out |= vk::AccessFlags2::SHADER_WRITE; }
        if a.contains(AccessFlags::COLOR_ATTACHMENT_READ)  { out |= vk::AccessFlags2::COLOR_ATTACHMENT_READ; }
        if a.contains(AccessFlags::COLOR_ATTACHMENT_WRITE) { out |= vk::AccessFlags2::COLOR_ATTACHMENT_WRITE; }
        if a.contains(AccessFlags::DEPTH_STENCIL_READ)     { out |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ; }
        if a.contains(AccessFlags::DEPTH_STENCIL_WRITE)    { out |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE; }
        if a.contains(AccessFlags::TRANSFER_READ)          { out |= vk::AccessFlags2::TRANSFER_READ; }
        if a.contains(AccessFlags::TRANSFER_WRITE)         { out |= vk::AccessFlags2::TRANSFER_WRITE; }
        if a.contains(AccessFlags::MEMORY_READ)            { out |= vk::AccessFlags2::MEMORY_READ; }
        if a.contains(AccessFlags::MEMORY_WRITE)           { out |= vk::AccessFlags2::MEMORY_WRITE; }
        out
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyncPoint {
    pub stage: PipelineStages,
    pub access: AccessFlags,
}

impl SyncPoint {
    #[must_use]
    pub fn new(stage: PipelineStages, access: AccessFlags) -> Self {
        Self { stage, access }
    }

    pub const NONE: Self = Self { stage: PipelineStages::NONE, access: AccessFlags::NONE };
    pub const TRANSFER_READ: Self = Self { stage: PipelineStages::TRANSFER, access: AccessFlags::TRANSFER_READ };
    pub const TRANSFER_WRITE: Self = Self { stage: PipelineStages::TRANSFER, access: AccessFlags::TRANSFER_WRITE };
    pub const COLOR_ATTACHMENT_WRITE: Self = Self { stage: PipelineStages::COLOR_ATTACHMENT_OUTPUT, access: AccessFlags::COLOR_ATTACHMENT_WRITE };
    pub const SHADER_READ: Self = Self { stage: PipelineStages::FRAGMENT_SHADER, access: AccessFlags::SHADER_READ };
}

pub struct ImageBarrier {
    pub image: ImageHandle,
    pub aspect: Aspect,
    pub old_layout: ImageLayout,
    pub new_layout: ImageLayout,
    pub src_stage: PipelineStages,
    pub src_access: AccessFlags,
    pub dst_stage: PipelineStages,
    pub dst_access: AccessFlags,
    pub base_mip: u32,
    pub mip_count: u32,
    pub base_layer: u32,
    pub layer_count: u32,
}

impl ImageBarrier {
    #[must_use]
    pub fn new(image: ImageHandle, aspect: Aspect) -> Self {
        Self {
            image,
            aspect,
            old_layout: ImageLayout::Undefined,
            new_layout: ImageLayout::Undefined,
            src_stage: PipelineStages::NONE,
            src_access: AccessFlags::NONE,
            dst_stage: PipelineStages::NONE,
            dst_access: AccessFlags::NONE,
            base_mip: 0,
            mip_count: 1,
            base_layer: 0,
            layer_count: 1,
        }
    }

    #[must_use]
    pub fn with_src(mut self, sync: SyncPoint) -> Self {
        self.src_stage = sync.stage;
        self.src_access = sync.access;
        self
    }

    #[must_use]
    pub fn with_dst(mut self, sync: SyncPoint) -> Self {
        self.dst_stage = sync.stage;
        self.dst_access = sync.access;
        self
    }

    #[must_use]
    pub fn with_layouts(mut self, old: ImageLayout, new: ImageLayout) -> Self {
        self.old_layout = old;
        self.new_layout = new;
        self
    }

    #[must_use]
    pub fn with_subresource(mut self, base_mip: u32, mip_count: u32, base_layer: u32, layer_count: u32) -> Self {
        self.base_mip = base_mip;
        self.mip_count = mip_count;
        self.base_layer = base_layer;
        self.layer_count = layer_count;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

impl Viewport {
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height, min_depth: 0.0, max_depth: 1.0 }
    }

    #[must_use]
    pub fn from_extent(width: u32, height: u32) -> Self {
        Self::new(0.0, 0.0, width as f32, height as f32)
    }

    #[must_use]
    pub fn with_depth(mut self, min: f32, max: f32) -> Self {
        self.min_depth = min;
        self.max_depth = max;
        self
    }
}

impl From<Viewport> for vk::Viewport {
    fn from(v: Viewport) -> Self {
        vk::Viewport {
            x: v.x,
            y: v.y,
            width: v.width,
            height: v.height,
            min_depth: v.min_depth,
            max_depth: v.max_depth,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlitFilter {
    Nearest,
    Linear,
}

impl From<BlitFilter> for vk::Filter {
    fn from(f: BlitFilter) -> Self {
        match f {
            BlitFilter::Nearest => vk::Filter::NEAREST,
            BlitFilter::Linear => vk::Filter::LINEAR,
        }
    }
}

pub struct BlitRegion {
    pub src_aspect: Aspect,
    pub src_mip: u32,
    pub src_base_layer: u32,
    pub src_layer_count: u32,
    pub src_offsets: [[i32; 3]; 2],
    pub dst_aspect: Aspect,
    pub dst_mip: u32,
    pub dst_base_layer: u32,
    pub dst_layer_count: u32,
    pub dst_offsets: [[i32; 3]; 2],
}

impl BlitRegion {
    #[must_use]
    pub fn color(src_extent: [u32; 2], dst_extent: [u32; 2]) -> Self {
        Self {
            src_aspect: Aspect::Color,
            src_mip: 0,
            src_base_layer: 0,
            src_layer_count: 1,
            src_offsets: [
                [0, 0, 0],
                [src_extent[0].cast_signed(), src_extent[1].cast_signed(), 1],
            ],
            dst_aspect: Aspect::Color,
            dst_mip: 0,
            dst_base_layer: 0,
            dst_layer_count: 1,
            dst_offsets: [
                [0, 0, 0],
                [dst_extent[0].cast_signed(), dst_extent[1].cast_signed(), 1],
            ],
        }
    }
}

impl From<&BlitRegion> for vk::ImageBlit2<'_> {
    fn from(r: &BlitRegion) -> Self {
        vk::ImageBlit2::default()
            .src_subresource(vk::ImageSubresourceLayers {
                aspect_mask: r.src_aspect.into(),
                mip_level: r.src_mip,
                base_array_layer: r.src_base_layer,
                layer_count: r.src_layer_count,
            })
            .src_offsets([
                vk::Offset3D { x: r.src_offsets[0][0], y: r.src_offsets[0][1], z: r.src_offsets[0][2] },
                vk::Offset3D { x: r.src_offsets[1][0], y: r.src_offsets[1][1], z: r.src_offsets[1][2] },
            ])
            .dst_subresource(vk::ImageSubresourceLayers {
                aspect_mask: r.dst_aspect.into(),
                mip_level: r.dst_mip,
                base_array_layer: r.dst_base_layer,
                layer_count: r.dst_layer_count,
            })
            .dst_offsets([
                vk::Offset3D { x: r.dst_offsets[0][0], y: r.dst_offsets[0][1], z: r.dst_offsets[0][2] },
                vk::Offset3D { x: r.dst_offsets[1][0], y: r.dst_offsets[1][1], z: r.dst_offsets[1][2] },
            ])
    }
}

#[derive(Clone, Copy)]
pub struct BlitImageInfo<'a> {
    pub src: &'a ImageHandle,
    pub src_layout: ImageLayout,
    pub dst: &'a ImageHandle,
    pub dst_layout: ImageLayout,
    pub regions: &'a [BlitRegion],
    pub filter: BlitFilter,
}

#[derive(Clone, Copy, Debug)]
pub struct BufferImageCopy {
    pub buffer_offset: u64,
    pub buffer_row_length: u32,
    pub buffer_image_height: u32,
    pub aspect: Aspect,
    pub mip_level: u32,
    pub base_array_layer: u32,
    pub layer_count: u32,
    pub image_offset: [i32; 3],
    pub image_extent: [u32; 3],
}

impl From<BufferImageCopy> for vk::BufferImageCopy {
    fn from(v: BufferImageCopy) -> Self {
        vk::BufferImageCopy {
            buffer_offset: v.buffer_offset,
            buffer_row_length: v.buffer_row_length,
            buffer_image_height: v.buffer_image_height,
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: v.aspect.into(),
                mip_level: v.mip_level,
                base_array_layer: v.base_array_layer,
                layer_count: v.layer_count
            },
            image_offset: vk::Offset3D::default().x(v.image_offset[0]).y(v.image_offset[1]).z(v.image_offset[2]),
            image_extent: vk::Extent3D::default().width(v.image_extent[0]).height(v.image_extent[1]).depth(v.image_extent[2]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferCopy {
    pub src_offset: u64,
    pub dst_offset: u64,
    pub size:       u64,
}

impl From<BufferCopy> for vk::BufferCopy {
    fn from(c: BufferCopy) -> Self {
        vk::BufferCopy {
            src_offset: c.src_offset,
            dst_offset: c.dst_offset,
            size:       c.size,
        }
    }
}


#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IndexRange {
    pub first: u32,
    pub count: u32,
}

impl IndexRange {
    #[must_use]
    pub const fn new(first: u32, count: u32) -> Self {
        Self { first, count }
    }

    #[must_use]
    pub const fn end(self) -> u32 {
        self.first + self.count
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.count == 0
    }

    pub fn try_extend(&mut self, next: Self) -> bool {
        if self.end() == next.first {
            self.count += next.count;
            true
        } else {
            false
        }
    }
}

impl From<IndexRange> for std::ops::Range<u32> {
    fn from(r: IndexRange) -> Self {
        r.first..r.end()
    }
}

