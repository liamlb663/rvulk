use ash::vk;
use bitflags::bitflags;

use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorClearValue {
    ColorFloat([f32; 4]),
    ColorUint([u32; 4]),
    ColorInt([i32; 4]),
}

impl From<ColorClearValue> for vk::ClearValue {
    fn from(v: ColorClearValue) -> Self {
        match v {
            ColorClearValue::ColorFloat(c) => vk::ClearValue {
                color: vk::ClearColorValue { float32: c },
            },
            ColorClearValue::ColorUint(c) => vk::ClearValue {
                color: vk::ClearColorValue { uint32: c },
            },
            ColorClearValue::ColorInt(c) => vk::ClearValue {
                color: vk::ClearColorValue { int32: c },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DepthStencilClearValue {
    DepthStencil { depth: f32, stencil: u32 },
    DepthOnly(f32),
    StencilOnly(u32),
}

impl From<DepthStencilClearValue> for vk::ClearValue {
    fn from(v: DepthStencilClearValue) -> Self {
        let (depth, stencil) = match v {
            DepthStencilClearValue::DepthStencil { depth, stencil } => (depth, stencil),
            DepthStencilClearValue::DepthOnly(depth) => (depth, 0),
            DepthStencilClearValue::StencilOnly(stencil) => (1.0, stencil),
        };
        vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth, stencil } }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ResolveDesc {
    pub mode: ResolveMode,
    pub format: Option<ImageFormat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorAttachmentDesc {
    pub format: ImageFormat,
    pub samples: SampleCount,
    pub load: LoadOp,
    pub store: StoreOp,
    pub resolve: Option<ResolveDesc>,
}

pub struct DepthStencilResolveDesc {
    pub depth_mode: ResolveMode,
    pub stencil_mode: ResolveMode,
    pub format: Option<ImageFormat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DepthStencilAttachmentDesc {
    pub format: ImageFormat,
    pub samples: SampleCount,
    pub depth_load: LoadOp,
    pub depth_store: StoreOp,
    pub stencil_load: LoadOp,
    pub stencil_store: StoreOp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RenderingInfoDesc {
    pub render_area: Rect2D,
    pub layer_count: u32,
    pub view_mask: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderingDesc {
    pub info: RenderingInfoDesc,
    pub colors: Vec<ColorAttachmentDesc>,
    pub depth_stencil: Option<DepthStencilAttachmentDesc>,
}

pub struct ResolveBinding {
    pub view: ImageViewHandle,
    pub layout: ImageLayout,
    pub mode_override: Option<ResolveMode>,
}

pub struct ColorAttachmentBinding {
    pub view: Option<ImageViewHandle>,
    pub layout: ImageLayout,
    pub clear: Option<ColorClearValue>,
    pub resolve: Option<ResolveBinding>,
}

pub struct DepthStencilAttachmentBinding {
    pub view: ImageViewHandle,
    pub layout: ImageLayout,
    pub clear: Option<DepthStencilClearValue>,
    pub resolve_view: Option<ImageViewHandle>,
    pub resolve_layout: Option<ImageLayout>,
}

pub struct RenderingBindings<'a> {
    pub colors: &'a [ColorAttachmentBinding],
    pub depth_stencil: Option<DepthStencilAttachmentBinding>,
}

