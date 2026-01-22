use std::marker::PhantomData;

use ash::vk;
use bitflags::bitflags;
use smallvec::SmallVec;

use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClearValue {
    ColorFloat([f32; 4]),
    ColorUint([u32; 4]),
    ColorInt([i32; 4]),
    DepthStencil { depth: f32, stencil: u32 },
}

impl From<ClearValue> for vk::ClearValue {
    fn from(v: ClearValue) -> Self {
        match v {
            ClearValue::ColorFloat(c) => vk::ClearValue {
                color: vk::ClearColorValue { float32: c },
            },
            ClearValue::ColorUint(c) => vk::ClearValue {
                color: vk::ClearColorValue { uint32: c },
            },
            ClearValue::ColorInt(c) => vk::ClearValue {
                color: vk::ClearColorValue { int32: c },
            },
            ClearValue::DepthStencil { depth, stencil } => vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue { depth, stencil },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoadOp {
    Load,
    Clear(ClearValue),
    DontCare,
}

impl From<LoadOp> for vk::AttachmentLoadOp {
    fn from(op: LoadOp) -> Self {
        match op {
            LoadOp::Load => vk::AttachmentLoadOp::LOAD,
            LoadOp::Clear(_) => vk::AttachmentLoadOp::CLEAR,
            LoadOp::DontCare => vk::AttachmentLoadOp::DONT_CARE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StoreOp {
    Store,
    DontCare,
}

impl From<StoreOp> for vk::AttachmentStoreOp {
    fn from(op: StoreOp) -> Self {
        match op {
            StoreOp::Store => vk::AttachmentStoreOp::STORE,
            StoreOp::DontCare => vk::AttachmentStoreOp::DONT_CARE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect2D {
    pub offset: [i32; 2],
    pub extent: [u32; 2],
}

impl Rect2D {
    pub fn from_slices(offset: [i32; 2], extent: [u32; 2]) -> Self {
        Self { offset, extent }
    }

    pub fn from_individual(offset_x: i32, offset_y: i32, extent_x: u32, extent_y: u32) -> Self {
        Self {
            offset: [offset_x, offset_y],
            extent: [extent_x, extent_y]
        }
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ResolveMode: u32 {
        const NONE          = 0;
        const ZEROTH_SAMPLE = 1 << 0;
        const AVERAGE       = 1 << 1;
        const MINIMUM       = 1 << 2;
        const MAXIMUM       = 1 << 3;
    }
}

/// Attachment Descriptors

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttachmentDesc<K> {
    pub format: ImageFormat,
    pub load_op: LoadOp,
    pub store_op: StoreOp,
    _kind: PhantomData<K>
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorKind {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DepthKind {}

pub type ColorAttachmentDesc = AttachmentDesc<ColorKind>;
pub type DepthAttachmentDesc = AttachmentDesc<DepthKind>;

impl<K> AttachmentDesc<K> {
    pub fn new(format: ImageFormat) -> Self {
        Self { format, load_op: LoadOp::DontCare, store_op: StoreOp::Store, _kind: PhantomData }
    }

    pub fn load_store(mut self, load: LoadOp) -> Self {
        self.load_op = load;
        self
    }

    pub fn store(mut self, store: StoreOp) -> Self {
        self.store_op = store;
        self
    }
}

impl AttachmentDesc<DepthKind> {
    pub fn clear(mut self, clear: ClearValue) -> Self {
        debug_assert!(matches!(clear, ClearValue::DepthStencil { .. }));
        self.load_op = LoadOp::Clear(clear);
        self
    }
}

impl AttachmentDesc<ColorKind> {
    pub fn clear(mut self, clear: ClearValue) -> Self {
        debug_assert!(!matches!(clear, ClearValue::DepthStencil { .. }));
        self.load_op = LoadOp::Clear(clear);
        self
    }
}

#[derive(Clone, Debug)]
pub struct RenderTargetDesc {
    pub colors: SmallVec<[ColorAttachmentDesc; 4]>,
    pub depth: Option<DepthAttachmentDesc>,
    pub samples: SampleCount,
}

impl RenderTargetDesc {
    pub fn new() -> Self {
        Self {
            colors: SmallVec::new(),
            depth: None,
            samples: SampleCount::X1,
        }
    }

    pub fn samples(mut self, samples: SampleCount) -> Self {
        self.samples = samples;
        self
    }

    pub fn color(mut self, desc: ColorAttachmentDesc) -> Self {
        self.colors.push(desc);
        self
    }

    pub fn depth(mut self, desc: DepthAttachmentDesc) -> Self {
        self.depth = Some(desc);
        self
    }
}

/// Attachments


