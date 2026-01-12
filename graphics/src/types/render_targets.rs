use ash::vk;
use bitflags::bitflags;

use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadOp {
    Load,
    Clear,
    DontCare,
}

impl From<LoadOp> for vk::AttachmentLoadOp {
    fn from(op: LoadOp) -> Self {
        match op {
            LoadOp::Load => vk::AttachmentLoadOp::LOAD,
            LoadOp::Clear => vk::AttachmentLoadOp::CLEAR,
            LoadOp::DontCare => vk::AttachmentLoadOp::DONT_CARE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

pub struct ResolveDesc {
    pub mode: ResolveMode,
    pub view: ImageHandle,
    pub state: ImageState,
}

pub struct ColorAttachmentDesc {
    pub format: ImageFormat,
    pub samples: SampleCount,

    pub load_op: LoadOp,
    pub store_op: StoreOp,

    pub state: ImageState,
    pub final_state: Option<ImageState>,

    pub clear_value: Option<ClearValue>,
    pub resolve: Option<ResolveDesc>,
}

pub struct DepthStencilAttachmentDesc {
    pub format: ImageFormat,
    pub samples: SampleCount,

    pub depth_load_op: LoadOp,
    pub depth_store_op: StoreOp,

    pub stencil_load_op: LoadOp,
    pub stencil_store_op: StoreOp,

    pub state: ImageState,
    pub final_state: Option<ImageState>,

    pub clear_value: Option<ClearValue>,
    pub resolve: Option<ResolveDesc>,
}

pub struct RenderTargetDesc {
    pub render_area: Rect2D,
    pub layer_count: u32,

    pub view_mask: u32,

    pub colors: Vec<ColorAttachmentDesc>,
    pub depth_stencil: Option<DepthStencilAttachmentDesc>,
}

pub struct AttachmentView {
    pub image: ImageHandle,
    pub view: ImageViewHandle,
}

pub struct ColorAttachment {
    pub main: AttachmentView,
    pub resolve: Option<AttachmentView>,
}

pub struct DepthStencilAttachment {
    pub main: AttachmentView,
    pub resolve: Option<AttachmentView>,
}

pub struct RenderTarget {
    pub desc: RenderTargetDesc,
    pub colors: Vec<ColorAttachment>,
    pub depth_stencil: Option<DepthStencilAttachment>,
}

