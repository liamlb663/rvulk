use ash::vk;
use bitflags::bitflags;
use smallvec::SmallVec;

use crate::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClearColor {
    ColorFloat([f32; 4]),
    ColorUint([u32; 4]),
    ColorInt([i32; 4]),
}

impl From<ClearColor> for vk::ClearValue {
    fn from(v: ClearColor) -> Self {
        match v {
            ClearColor::ColorFloat(c) => vk::ClearValue {
                color: vk::ClearColorValue { float32: c },
            },
            ClearColor::ColorUint(c) => vk::ClearValue {
                color: vk::ClearColorValue { uint32: c },
            },
            ClearColor::ColorInt(c) => vk::ClearValue {
                color: vk::ClearColorValue { int32: c },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClearDepthStencil {
    DepthStencil { depth: f32, stencil: u32 },
    DepthOnly(f32),
    StencilOnly(u32),
}

impl From<ClearDepthStencil> for vk::ClearValue {
    fn from(v: ClearDepthStencil) -> Self {
        let (depth, stencil) = match v {
            ClearDepthStencil::DepthStencil { depth, stencil } => (depth, stencil),
            ClearDepthStencil::DepthOnly(depth) => (depth, 0),
            ClearDepthStencil::StencilOnly(stencil) => (1.0, stencil),
        };
        vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth, stencil } }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoadOp {
    Preserve,
    Clear,
    Discard,
}

impl From<LoadOp> for vk::AttachmentLoadOp {
    fn from(op: LoadOp) -> Self {
        match op {
            LoadOp::Preserve => vk::AttachmentLoadOp::LOAD,
            LoadOp::Clear => vk::AttachmentLoadOp::CLEAR,
            LoadOp::Discard => vk::AttachmentLoadOp::DONT_CARE,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum StoreOp {
    Store,
    Discard,
}

impl From<StoreOp> for vk::AttachmentStoreOp {
    fn from(op: StoreOp) -> Self {
        match op {
            StoreOp::Store => vk::AttachmentStoreOp::STORE,
            StoreOp::Discard => vk::AttachmentStoreOp::DONT_CARE,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct RenderArea {
    pub offset: [i32; 2],
    pub extent: [u32; 2],
}

impl RenderArea {
    pub fn new(offset: [i32; 2], extent: [u32; 2]) -> Self {
        Self { offset, extent }
    }

    pub fn from_xywh(offset_x: i32, offset_y: i32, extent_x: u32, extent_y: u32) -> Self {
        Self {
            offset: [offset_x, offset_y],
            extent: [extent_x, extent_y]
        }
    }

    pub fn from_extent(extent: [u32; 2]) -> Self {
        Self {
            offset: [0, 0],
            extent,
        }
    }
}

impl From<RenderArea> for vk::Rect2D {
    fn from(value: RenderArea) -> Self {
        Self {
            offset: vk::Offset2D { x: value.offset[0], y: value.offset[1] },
            extent: vk::Extent2D { width: value.extent[0], height: value.extent[1] },
        }
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MsaaResolveMode: u32 {
        const NONE          = 0;
        const ZEROTH_SAMPLE = 1 << 0;
        const AVERAGE       = 1 << 1;
        const MINIMUM       = 1 << 2;
        const MAXIMUM       = 1 << 3;
    }
}

impl From<MsaaResolveMode> for vk::ResolveModeFlags {
    fn from(value: MsaaResolveMode) -> Self {
        let mut output = Self::empty();

        if value.contains(MsaaResolveMode::NONE)            { output |= Self::NONE }
        if value.contains(MsaaResolveMode::ZEROTH_SAMPLE)   { output |= Self::SAMPLE_ZERO }
        if value.contains(MsaaResolveMode::AVERAGE)         { output |= Self::AVERAGE }
        if value.contains(MsaaResolveMode::MINIMUM)         { output |= Self::MIN }
        if value.contains(MsaaResolveMode::MAXIMUM)         { output |= Self::MAX }

        output
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorAttachmentConfig {
    pub format: ImageFormat,
    pub samples: SampleCount,
    pub load: LoadOp,
    pub store: StoreOp,
    pub resolve: Option<MsaaResolveMode>,
}

impl ColorAttachmentConfig {
    pub fn new(
        format: ImageFormat,
        samples: SampleCount,
        load: LoadOp,
        store: StoreOp,
        resolve: Option<MsaaResolveMode>
    ) -> Self {
        Self { format, samples, load, store, resolve }
    }

    pub fn clear_store(format: ImageFormat, samples: SampleCount, resolve: Option<MsaaResolveMode>) -> Self {
        Self::new(format, samples, LoadOp::Clear, StoreOp::Store, resolve)
    }

    pub fn preserve_store(format: ImageFormat, samples: SampleCount, resolve: Option<MsaaResolveMode>) -> Self {
        Self::new(format, samples, LoadOp::Preserve, StoreOp::Store, resolve)
    }

    pub fn discard_store(format: ImageFormat, samples: SampleCount, resolve: Option<MsaaResolveMode>) -> Self {
        Self::new(format, samples, LoadOp::Discard, StoreOp::Store, resolve)
    }

    pub fn default(format: ImageFormat, load: LoadOp) -> Self {
        Self::new(format, SampleCount::X1, load, StoreOp::Store, None)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DepthStencilResolveConfig {
    pub depth_mode: MsaaResolveMode,
    pub stencil_mode: MsaaResolveMode,
    pub format: Option<ImageFormat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DepthStencilAttachmentConfig {
    pub format: ImageFormat,
    pub samples: SampleCount,
    pub depth_load: LoadOp,
    pub depth_store: StoreOp,
    pub stencil_load: LoadOp,
    pub stencil_store: StoreOp,
    pub resolve: Option<DepthStencilResolveConfig>,
}

impl DepthStencilAttachmentConfig {
    pub fn new(
        format: ImageFormat,
        samples: SampleCount,
        depth_load: LoadOp,
        depth_store: StoreOp,
        stencil_load: LoadOp,
        stencil_store: StoreOp,
        resolve: Option<DepthStencilResolveConfig>,
    ) -> Self {
        Self { format, samples, depth_load, depth_store, stencil_load, stencil_store, resolve }
    }

    pub fn clear_store(
        format: ImageFormat,
        samples: SampleCount,
    ) -> Self {
        Self::new(
            format,
            samples,
            LoadOp::Clear,
            StoreOp::Store,
            LoadOp::Clear,
            StoreOp::Store,
            None,
        )
    }

    pub fn depth_only_clear_store(
        format: ImageFormat,
        samples: SampleCount,
    ) -> Self {
        Self::new(
            format,
            samples,
            LoadOp::Clear,
            StoreOp::Store,
            LoadOp::Discard,
            StoreOp::Discard,
            None,
        )
    }

    pub fn with_resolve(mut self, resolve: DepthStencilResolveConfig) -> Self {
        self.resolve = Some(resolve);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RenderParams {
    pub render_area: RenderArea,
    pub layer_count: u32,
    pub view_mask: u32,
}

impl RenderParams {
    pub fn new(render_area: RenderArea, layer_count: u32, view_mask: u32) -> Self {
        Self { render_area, layer_count, view_mask }
    }

    pub fn single_layer(render_area: RenderArea) -> Self {
        Self::new(render_area, 1, 0)
    }

    pub fn with_layers(mut self, layer_count: u32) -> Self {
        self.layer_count = layer_count;
        self

    }

    pub fn with_view_mask(mut self, view_mask: u32) -> Self {
        self.view_mask = view_mask;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderConfig {
    pub info: RenderParams,
    pub colors: SmallVec<[ColorAttachmentConfig; 4]>,
    pub depth_stencil: Option<DepthStencilAttachmentConfig>,
}

impl RenderConfig {
    pub fn new(
        info: RenderParams,
        colors: SmallVec<[ColorAttachmentConfig; 4]>,
        depth_stencil: Option<DepthStencilAttachmentConfig>,
    ) -> Self {
        Self { info, colors, depth_stencil }
    }

    pub fn empty(info: RenderParams) -> Self {
        Self { info, colors: SmallVec::new(), depth_stencil: None }
    }

    pub fn with_color(mut self, color: ColorAttachmentConfig) -> Self {
        self.colors.push(color);
        self
    }

    pub fn with_colors<I>(mut self, colors: I) -> Self
    where
        I: IntoIterator<Item = ColorAttachmentConfig>,
    {
        self.colors.extend(colors);
        self
    }

    pub fn with_depth_stencil(mut self, ds: DepthStencilAttachmentConfig) -> Self {
        self.depth_stencil = Some(ds);
        self
    }

    pub fn without_depth_stencil(mut self) -> Self {
        self.depth_stencil = None;
        self
    }
}

pub struct ResolveTargetBinding {
    pub view: ImageViewHandle,
    pub layout: ImageLayout,
    pub mode_override: Option<MsaaResolveMode>,
}

impl ResolveTargetBinding {
    pub fn new(view: ImageViewHandle, layout: ImageLayout) -> Self {
        Self { view, layout, mode_override: None }
    }

    pub fn with_mode_override(mut self, mode: MsaaResolveMode) -> Self {
        self.mode_override = Some(mode);
        self
    }
}

pub struct ColorTargetBinding {
    pub view: Option<ImageViewHandle>,
    pub layout: ImageLayout,
    pub clear: Option<ClearColor>,
    pub resolve: Option<ResolveTargetBinding>,
}

impl ColorTargetBinding {
    pub fn new(view: Option<ImageViewHandle>, layout: ImageLayout) -> Self {
        Self { view, layout, clear: None, resolve: None }
    }

    pub fn from_view(view: ImageViewHandle, layout: ImageLayout) -> Self {
        Self::new(Some(view), layout)
    }

    pub fn empty(layout: ImageLayout) -> Self {
        Self::new(None, layout)
    }

    pub fn with_clear(mut self, clear: ClearColor) -> Self {
        self.clear = Some(clear);
        self
    }

    pub fn with_resolve(mut self, resolve: ResolveTargetBinding) -> Self {
        self.resolve = Some(resolve);
        self
    }

    pub fn without_resolve(mut self) -> Self {
        self.resolve = None;
        self
    }
}

pub struct DepthStencilTargetBinding {
    pub view: ImageViewHandle,
    pub layout: ImageLayout,
    pub clear: Option<ClearDepthStencil>,
    pub resolve: Option<ResolveTargetBinding>,
}

impl DepthStencilTargetBinding {
    pub fn new(view: ImageViewHandle, layout: ImageLayout) -> Self {
        Self {
            view,
            layout,
            clear: None,
            resolve: None,
        }
    }

    pub fn with_clear(mut self, clear: ClearDepthStencil) -> Self {
        self.clear = Some(clear);
        self
    }

    pub fn with_resolve(mut self, resolve: ResolveTargetBinding) -> Self {
        self.resolve = Some(resolve);
        self
    }

    pub fn without_resolve(mut self) -> Self {
        self.resolve = None;
        self
    }
}


pub struct RenderTargets<> {
    pub render_config: RenderConfig,
    pub colors: SmallVec<[ColorTargetBinding; 4]>,
    pub depth_stencil: Option<DepthStencilTargetBinding>,
}

impl RenderTargets {
    pub fn new(
        render_config: RenderConfig,
        colors: SmallVec<[ColorTargetBinding; 4]>,
        depth_stencil: Option<DepthStencilTargetBinding>,
    ) -> Self {
        Self { render_config, colors, depth_stencil }
    }

    pub fn colors_only(
        render_config: RenderConfig,
        colors: SmallVec<[ColorTargetBinding; 4]>,
    ) -> Self {
        Self { render_config, colors, depth_stencil: None }
    }

    pub fn with_depth_stencil(mut self, ds: DepthStencilTargetBinding) -> Self {
        self.depth_stencil = Some(ds);
        self
    }

    pub fn without_depth_stencil(mut self) -> Self {
        self.depth_stencil = None;
        self
    }
}

