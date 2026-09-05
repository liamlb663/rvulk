use ash::vk;
use bitflags::bitflags;
use smallvec::SmallVec;

use crate::prelude::{ImageFormat, PipelineLayoutHandle, SampleCount, Viewport, RenderArea, VertexLayout};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimitiveTopology {
    PointList,
    LineList,
    LineStrip,
    TriangleList,
    TriangleStrip,
    TriangleFan,
}

impl From<PrimitiveTopology> for vk::PrimitiveTopology {
    fn from(t: PrimitiveTopology) -> Self {
        match t {
            PrimitiveTopology::PointList     => vk::PrimitiveTopology::POINT_LIST,
            PrimitiveTopology::LineList      => vk::PrimitiveTopology::LINE_LIST,
            PrimitiveTopology::LineStrip     => vk::PrimitiveTopology::LINE_STRIP,
            PrimitiveTopology::TriangleList  => vk::PrimitiveTopology::TRIANGLE_LIST,
            PrimitiveTopology::TriangleStrip => vk::PrimitiveTopology::TRIANGLE_STRIP,
            PrimitiveTopology::TriangleFan   => vk::PrimitiveTopology::TRIANGLE_FAN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PolygonMode { Fill, Line, Point }

impl From<PolygonMode> for vk::PolygonMode {
    fn from(m: PolygonMode) -> Self {
        match m {
            PolygonMode::Fill  => vk::PolygonMode::FILL,
            PolygonMode::Line  => vk::PolygonMode::LINE,
            PolygonMode::Point => vk::PolygonMode::POINT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CullMode { None, Front, Back, FrontAndBack }

impl From<CullMode> for vk::CullModeFlags {
    fn from(m: CullMode) -> Self {
        match m {
            CullMode::None         => vk::CullModeFlags::NONE,
            CullMode::Front        => vk::CullModeFlags::FRONT,
            CullMode::Back         => vk::CullModeFlags::BACK,
            CullMode::FrontAndBack => vk::CullModeFlags::FRONT_AND_BACK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrontFace { Clockwise, CounterClockwise }

impl From<FrontFace> for vk::FrontFace {
    fn from(f: FrontFace) -> Self {
        match f {
            FrontFace::Clockwise        => vk::FrontFace::CLOCKWISE,
            FrontFace::CounterClockwise => vk::FrontFace::COUNTER_CLOCKWISE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBias {
    pub constant_factor: f32,
    pub clamp: f32,
    pub slope_factor: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RasterizationState {
    pub polygon_mode: PolygonMode,
    pub cull_mode: CullMode,
    pub front_face: FrontFace,
    pub line_width: f32,
    pub depth_clamp: bool,
    pub depth_bias: Option<DepthBias>,
}

impl Default for RasterizationState {
    fn default() -> Self {
        Self {
            polygon_mode: PolygonMode::Fill,
            cull_mode: CullMode::None,
            front_face: FrontFace::CounterClockwise,
            line_width: 1.0,
            depth_clamp: false,
            depth_bias: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultisampleState {
    pub samples: SampleCount,
    /// Enables sample shading; the value is the minimum fraction of samples shaded.
    pub sample_shading: Option<f32>,
}

impl Default for MultisampleState {
    fn default() -> Self {
        Self { samples: SampleCount::X1, sample_shading: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompareOp {
    Never, Less, Equal, LessOrEqual,
    Greater, NotEqual, GreaterOrEqual, Always,
}

impl From<CompareOp> for vk::CompareOp {
    fn from(op: CompareOp) -> Self {
        match op {
            CompareOp::Never          => vk::CompareOp::NEVER,
            CompareOp::Less           => vk::CompareOp::LESS,
            CompareOp::Equal          => vk::CompareOp::EQUAL,
            CompareOp::LessOrEqual    => vk::CompareOp::LESS_OR_EQUAL,
            CompareOp::Greater        => vk::CompareOp::GREATER,
            CompareOp::NotEqual       => vk::CompareOp::NOT_EQUAL,
            CompareOp::GreaterOrEqual => vk::CompareOp::GREATER_OR_EQUAL,
            CompareOp::Always         => vk::CompareOp::ALWAYS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StencilOp {
    Keep, Zero, Replace,
    IncrementClamp, DecrementClamp,
    Invert,
    IncrementWrap, DecrementWrap,
}

impl From<StencilOp> for vk::StencilOp {
    fn from(op: StencilOp) -> Self {
        match op {
            StencilOp::Keep           => vk::StencilOp::KEEP,
            StencilOp::Zero           => vk::StencilOp::ZERO,
            StencilOp::Replace        => vk::StencilOp::REPLACE,
            StencilOp::IncrementClamp => vk::StencilOp::INCREMENT_AND_CLAMP,
            StencilOp::DecrementClamp => vk::StencilOp::DECREMENT_AND_CLAMP,
            StencilOp::Invert         => vk::StencilOp::INVERT,
            StencilOp::IncrementWrap  => vk::StencilOp::INCREMENT_AND_WRAP,
            StencilOp::DecrementWrap  => vk::StencilOp::DECREMENT_AND_WRAP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StencilOpState {
    pub fail_op: StencilOp,
    pub pass_op: StencilOp,
    pub depth_fail_op: StencilOp,
    pub compare_op: CompareOp,
    pub compare_mask: u32,
    pub write_mask: u32,
    pub reference: u32,
}

impl Default for StencilOpState {
    fn default() -> Self {
        Self {
            fail_op: StencilOp::Keep,
            pass_op: StencilOp::Keep,
            depth_fail_op: StencilOp::Keep,
            compare_op: CompareOp::Always,
            compare_mask: 0xFF,
            write_mask: 0xFF,
            reference: 0,
        }
    }
}

impl From<StencilOpState> for vk::StencilOpState {
    fn from(s: StencilOpState) -> Self {
        vk::StencilOpState {
            fail_op: s.fail_op.into(),
            pass_op: s.pass_op.into(),
            depth_fail_op: s.depth_fail_op.into(),
            compare_op: s.compare_op.into(),
            compare_mask: s.compare_mask,
            write_mask: s.write_mask,
            reference: s.reference,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StencilDynamicState {
    pub front: StencilOpState,
    pub back: StencilOpState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthStencilState {
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_compare: CompareOp,
    pub depth_bounds: Option<(f32, f32)>,
    pub stencil_test: bool,
    pub front: StencilOpState,
    pub back: StencilOpState,
}

impl Default for DepthStencilState {
    fn default() -> Self {
        Self {
            depth_test: true,
            depth_write: true,
            depth_compare: CompareOp::Less,
            depth_bounds: None,
            stencil_test: false,
            front: StencilOpState::default(),
            back: StencilOpState::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendFactor {
    Zero, One,
    SrcColor, OneMinusSrcColor,
    DstColor, OneMinusDstColor,
    SrcAlpha, OneMinusSrcAlpha,
    DstAlpha, OneMinusDstAlpha,
    ConstantColor, OneMinusConstantColor,
    ConstantAlpha, OneMinusConstantAlpha,
    SrcAlphaSaturate,
}

impl From<BlendFactor> for vk::BlendFactor {
    fn from(f: BlendFactor) -> Self {
        match f {
            BlendFactor::Zero                  => vk::BlendFactor::ZERO,
            BlendFactor::One                   => vk::BlendFactor::ONE,
            BlendFactor::SrcColor              => vk::BlendFactor::SRC_COLOR,
            BlendFactor::OneMinusSrcColor      => vk::BlendFactor::ONE_MINUS_SRC_COLOR,
            BlendFactor::DstColor              => vk::BlendFactor::DST_COLOR,
            BlendFactor::OneMinusDstColor      => vk::BlendFactor::ONE_MINUS_DST_COLOR,
            BlendFactor::SrcAlpha              => vk::BlendFactor::SRC_ALPHA,
            BlendFactor::OneMinusSrcAlpha      => vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            BlendFactor::DstAlpha              => vk::BlendFactor::DST_ALPHA,
            BlendFactor::OneMinusDstAlpha      => vk::BlendFactor::ONE_MINUS_DST_ALPHA,
            BlendFactor::ConstantColor         => vk::BlendFactor::CONSTANT_COLOR,
            BlendFactor::OneMinusConstantColor => vk::BlendFactor::ONE_MINUS_CONSTANT_COLOR,
            BlendFactor::ConstantAlpha         => vk::BlendFactor::CONSTANT_ALPHA,
            BlendFactor::OneMinusConstantAlpha => vk::BlendFactor::ONE_MINUS_CONSTANT_ALPHA,
            BlendFactor::SrcAlphaSaturate      => vk::BlendFactor::SRC_ALPHA_SATURATE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendOp { Add, Subtract, ReverseSubtract, Min, Max }

impl From<BlendOp> for vk::BlendOp {
    fn from(op: BlendOp) -> Self {
        match op {
            BlendOp::Add             => vk::BlendOp::ADD,
            BlendOp::Subtract        => vk::BlendOp::SUBTRACT,
            BlendOp::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
            BlendOp::Min             => vk::BlendOp::MIN,
            BlendOp::Max             => vk::BlendOp::MAX,
        }
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ColorComponents: u32 {
        const R   = 0x1;
        const G   = 0x2;
        const B   = 0x4;
        const A   = 0x8;
        const ALL = 0xF;
    }
}

impl From<ColorComponents> for vk::ColorComponentFlags {
    fn from(c: ColorComponents) -> Self {
        vk::ColorComponentFlags::from_raw(c.bits())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorBlendAttachment {
    pub blend_enable: bool,
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub color_op: BlendOp,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
    pub alpha_op: BlendOp,
    pub write_mask: ColorComponents,
}

impl ColorBlendAttachment {
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            blend_enable: false,
            src_color: BlendFactor::One,
            dst_color: BlendFactor::Zero,
            color_op: BlendOp::Add,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            alpha_op: BlendOp::Add,
            write_mask: ColorComponents::ALL,
        }
    }

    #[must_use]
    pub fn alpha_blend() -> Self {
        Self {
            blend_enable: true,
            src_color: BlendFactor::SrcAlpha,
            dst_color: BlendFactor::OneMinusSrcAlpha,
            color_op: BlendOp::Add,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            alpha_op: BlendOp::Add,
            write_mask: ColorComponents::ALL,
        }
    }

    #[must_use]
    pub fn additive() -> Self {
        Self {
            blend_enable: true,
            src_color: BlendFactor::SrcAlpha,
            dst_color: BlendFactor::One,
            color_op: BlendOp::Add,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            alpha_op: BlendOp::Add,
            write_mask: ColorComponents::ALL,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorBlendState {
    pub attachments: SmallVec<[ColorBlendAttachment; 4]>,
    pub blend_constants: [f32; 4],
}

impl ColorBlendState {
    #[must_use]
    pub fn disabled(count: usize) -> Self {
        Self {
            attachments: std::iter::repeat_n(ColorBlendAttachment::disabled(), count).collect(),
            blend_constants: [0.0; 4],
        }
    }
}

impl Default for ColorBlendState {
    fn default() -> Self {
        Self::disabled(1)
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct DynamicStateConfig: u32 {
        const VIEWPORT                      = 1 << 0;
        const SCISSOR                       = 1 << 1;
        const LINE_WIDTH                    = 1 << 2;
        const DEPTH_BIAS                    = 1 << 3;
        const BLEND_CONSTANTS               = 1 << 4;
        const DEPTH_BOUNDS                  = 1 << 5;
        const CULL_MODE                     = 1 << 6;
        const FRONT_FACE                    = 1 << 7;
        const PRIMITIVE_TOPOLOGY            = 1 << 8;
        const DEPTH_TEST_ENABLE             = 1 << 9;
        const DEPTH_WRITE_ENABLE            = 1 << 10;
        const DEPTH_COMPARE_OP              = 1 << 11;
        const STENCIL_TEST_ENABLE           = 1 << 12;
        const STENCIL_OP                    = 1 << 13;
        const RASTERIZER_DISCARD_ENABLE     = 1 << 14;
        const PRIMITIVE_RESTART_ENABLE      = 1 << 15;
        const DEPTH_BIAS_ENABLE             = 1 << 16;
    }
}

impl DynamicStateConfig {
    pub(crate) fn to_vk_states(self) -> Vec<vk::DynamicState> {
        let mut out = Vec::new();
        if self.contains(Self::VIEWPORT)                    { out.push(vk::DynamicState::VIEWPORT_WITH_COUNT); }
        if self.contains(Self::SCISSOR)                     { out.push(vk::DynamicState::SCISSOR_WITH_COUNT); }
        if self.contains(Self::LINE_WIDTH)                  { out.push(vk::DynamicState::LINE_WIDTH); }
        if self.contains(Self::DEPTH_BIAS)                  { out.push(vk::DynamicState::DEPTH_BIAS); }
        if self.contains(Self::BLEND_CONSTANTS)             { out.push(vk::DynamicState::BLEND_CONSTANTS); }
        if self.contains(Self::DEPTH_BOUNDS)                { out.push(vk::DynamicState::DEPTH_BOUNDS); }
        if self.contains(Self::CULL_MODE)                   { out.push(vk::DynamicState::CULL_MODE); }
        if self.contains(Self::FRONT_FACE)                  { out.push(vk::DynamicState::FRONT_FACE); }
        if self.contains(Self::PRIMITIVE_TOPOLOGY)          { out.push(vk::DynamicState::PRIMITIVE_TOPOLOGY); }
        if self.contains(Self::DEPTH_TEST_ENABLE)           { out.push(vk::DynamicState::DEPTH_TEST_ENABLE); }
        if self.contains(Self::DEPTH_WRITE_ENABLE)          { out.push(vk::DynamicState::DEPTH_WRITE_ENABLE); }
        if self.contains(Self::DEPTH_COMPARE_OP)            { out.push(vk::DynamicState::DEPTH_COMPARE_OP); }
        if self.contains(Self::STENCIL_TEST_ENABLE)         { out.push(vk::DynamicState::STENCIL_TEST_ENABLE); }
        if self.contains(Self::STENCIL_OP)                  { out.push(vk::DynamicState::STENCIL_OP); }
        if self.contains(Self::RASTERIZER_DISCARD_ENABLE)   { out.push(vk::DynamicState::RASTERIZER_DISCARD_ENABLE); }
        if self.contains(Self::PRIMITIVE_RESTART_ENABLE)    { out.push(vk::DynamicState::PRIMITIVE_RESTART_ENABLE); }
        if self.contains(Self::DEPTH_BIAS_ENABLE)           { out.push(vk::DynamicState::DEPTH_BIAS_ENABLE); }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineRenderingInfo {
    pub color_formats: SmallVec<[ImageFormat; 4]>,
    pub depth_format: Option<ImageFormat>,
    pub stencil_format: Option<ImageFormat>,
}

impl PipelineRenderingInfo {
    #[must_use]
    pub fn new() -> Self {
        Self { color_formats: SmallVec::new(), depth_format: None, stencil_format: None }
    }

    #[must_use]
    pub fn with_color(mut self, format: ImageFormat) -> Self {
        self.color_formats.push(format);
        self

    }

    #[must_use]
    pub fn with_depth(mut self, format: ImageFormat) -> Self {
        self.depth_format = Some(format);
        self
    }

    #[must_use]
    pub fn with_stencil(mut self, format: ImageFormat) -> Self {
        self.stencil_format = Some(format);
        self
    }
}

impl Default for PipelineRenderingInfo {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DynamicState {
    pub viewport: Option<Viewport>,
    pub scissor: Option<RenderArea>,
    pub line_width: Option<f32>,
    pub depth_bias: Option<DepthBias>,
    pub blend_constants: Option<[f32; 4]>,
    pub depth_bounds: Option<(f32, f32)>,

    pub cull_mode: Option<CullMode>,
    pub front_face: Option<FrontFace>,
    pub primitive_topology: Option<PrimitiveTopology>,
    pub depth_test_enable: Option<bool>,
    pub depth_write_enable: Option<bool>,
    pub depth_compare_op: Option<CompareOp>,
    pub stencil_test_enable: Option<bool>,
    pub stencil_op: Option<StencilDynamicState>,

    pub rasterizer_discard_enable: Option<bool>,
    pub primitive_restart_enable: Option<bool>,
    pub depth_bias_enable: Option<bool>,

    pub polygon_mode: Option<PolygonMode>,
    pub rasterization_samples: Option<SampleCount>,
    pub sample_mask: Option<u32>,
    pub alpha_to_coverage_enable: Option<bool>,
    pub logic_op_enable: Option<bool>,
    pub color_blend_enables: Option<SmallVec<[bool; 4]>>,
    pub color_blend_equations: Option<SmallVec<[ColorBlendAttachment; 4]>>,
    pub color_write_masks: Option<SmallVec<[ColorComponents; 4]>>,
}

impl DynamicState {
    #[must_use]
    pub fn to_flags(&self) -> DynamicStateConfig {
        let mut flags = DynamicStateConfig::empty();
        if self.viewport.is_some()                  { flags |= DynamicStateConfig::VIEWPORT; }
        if self.scissor.is_some()                   { flags |= DynamicStateConfig::SCISSOR; }
        if self.line_width.is_some()                { flags |= DynamicStateConfig::LINE_WIDTH; }
        if self.depth_bias.is_some()                { flags |= DynamicStateConfig::DEPTH_BIAS; }
        if self.blend_constants.is_some()           { flags |= DynamicStateConfig::BLEND_CONSTANTS; }
        if self.depth_bounds.is_some()              { flags |= DynamicStateConfig::DEPTH_BOUNDS; }
        if self.cull_mode.is_some()                 { flags |= DynamicStateConfig::CULL_MODE; }
        if self.front_face.is_some()                { flags |= DynamicStateConfig::FRONT_FACE; }
        if self.primitive_topology.is_some()        { flags |= DynamicStateConfig::PRIMITIVE_TOPOLOGY; }
        if self.depth_test_enable.is_some()         { flags |= DynamicStateConfig::DEPTH_TEST_ENABLE; }
        if self.depth_write_enable.is_some()        { flags |= DynamicStateConfig::DEPTH_WRITE_ENABLE; }
        if self.depth_compare_op.is_some()          { flags |= DynamicStateConfig::DEPTH_COMPARE_OP; }
        if self.stencil_test_enable.is_some()       { flags |= DynamicStateConfig::STENCIL_TEST_ENABLE; }
        if self.stencil_op.is_some()                { flags |= DynamicStateConfig::STENCIL_OP; }
        if self.rasterizer_discard_enable.is_some() { flags |= DynamicStateConfig::RASTERIZER_DISCARD_ENABLE; }
        if self.primitive_restart_enable.is_some()  { flags |= DynamicStateConfig::PRIMITIVE_RESTART_ENABLE; }
        if self.depth_bias_enable.is_some()         { flags |= DynamicStateConfig::DEPTH_BIAS_ENABLE; }
        flags
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct GraphicsPipelineLibraryStages: u32 {
        const VERTEX_INPUT_INTERFACE    = 0x1;
        const PRE_RASTERIZATION_SHADERS = 0x2;
        const FRAGMENT_SHADER           = 0x4;
        const FRAGMENT_OUTPUT_INTERFACE = 0x8;
    }
}

impl From<GraphicsPipelineLibraryStages> for vk::GraphicsPipelineLibraryFlagsEXT {
    fn from(s: GraphicsPipelineLibraryStages) -> Self {
        vk::GraphicsPipelineLibraryFlagsEXT::from_raw(s.bits())
    }
}

#[derive(Clone, PartialEq)]
pub enum GraphicsPipelineLibraryStageInfo {
    Monolithic,
    Library(GraphicsPipelineLibraryStages),
}

impl GraphicsPipelineLibraryStageInfo {
    #[must_use]
    pub fn is_library(&self) -> bool {
        matches!(self, GraphicsPipelineLibraryStageInfo::Library(_))
    }
}

#[derive(Clone, PartialEq)]
pub struct GraphicsPipelineInfo {
    pub layout: PipelineLayoutHandle,
    pub topology: PrimitiveTopology,
    pub rasterization: RasterizationState,
    pub multisample: MultisampleState,
    pub depth_stencil: Option<DepthStencilState>,
    pub color_blend: ColorBlendState,
    pub dynamic_state: DynamicStateConfig,
    pub rendering: PipelineRenderingInfo,
    pub library_stages: GraphicsPipelineLibraryStageInfo,
    pub vertex_input: Option<VertexLayout>,
    pub name: Option<String>,
}

