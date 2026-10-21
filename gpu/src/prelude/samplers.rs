use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    Nearest,
    Linear,
}

impl From<Filter> for vk::Filter {
    fn from(f: Filter) -> Self {
        match f {
            Filter::Nearest => vk::Filter::NEAREST,
            Filter::Linear  => vk::Filter::LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MipmapMode {
    Nearest,
    Linear,
}

impl From<MipmapMode> for vk::SamplerMipmapMode {
    fn from(m: MipmapMode) -> Self {
        match m {
            MipmapMode::Nearest => vk::SamplerMipmapMode::NEAREST,
            MipmapMode::Linear  => vk::SamplerMipmapMode::LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AddressMode {
    Repeat,
    MirroredRepeat,
    ClampToEdge,
    ClampToBorder,
}

impl From<AddressMode> for vk::SamplerAddressMode {
    fn from(a: AddressMode) -> Self {
        match a {
            AddressMode::Repeat         => vk::SamplerAddressMode::REPEAT,
            AddressMode::MirroredRepeat => vk::SamplerAddressMode::MIRRORED_REPEAT,
            AddressMode::ClampToEdge    => vk::SamplerAddressMode::CLAMP_TO_EDGE,
            AddressMode::ClampToBorder  => vk::SamplerAddressMode::CLAMP_TO_BORDER,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BorderColor {
    TransparentBlack,
    OpaqueBlack,
    OpaqueWhite,
}

impl From<BorderColor> for vk::BorderColor {
    fn from(c: BorderColor) -> Self {
        match c {
            BorderColor::TransparentBlack => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
            BorderColor::OpaqueBlack      => vk::BorderColor::FLOAT_OPAQUE_BLACK,
            BorderColor::OpaqueWhite      => vk::BorderColor::FLOAT_OPAQUE_WHITE,
        }
    }
}

pub struct SamplerInfo {
    pub mag_filter:     Filter,
    pub min_filter:     Filter,
    pub mip_mode:       MipmapMode,
    pub address_u:      AddressMode,
    pub address_v:      AddressMode,
    pub address_w:      AddressMode,
    pub mip_lod_bias:   f32,
    pub max_anisotropy: Option<f32>,
    pub min_lod:        f32,
    pub max_lod:        f32,
    pub border_color:   BorderColor,
    pub name:           Option<String>,
}

pub const LOD_CLAMP_NONE: f32 = vk::LOD_CLAMP_NONE;

impl SamplerInfo {
    #[must_use]
    pub fn linear_repeat() -> Self {
        Self {
            mag_filter:     Filter::Linear,
            min_filter:     Filter::Linear,
            mip_mode:       MipmapMode::Linear,
            address_u:      AddressMode::Repeat,
            address_v:      AddressMode::Repeat,
            address_w:      AddressMode::Repeat,
            mip_lod_bias:   0.0,
            max_anisotropy: None,
            min_lod:        0.0,
            max_lod:        LOD_CLAMP_NONE,
            border_color:   BorderColor::OpaqueBlack,
            name:           None,
        }
    }

    #[must_use]
    pub fn nearest_repeat() -> Self {
        Self {
            mag_filter:     Filter::Nearest,
            min_filter:     Filter::Nearest,
            mip_mode:       MipmapMode::Nearest,
            address_u:      AddressMode::Repeat,
            address_v:      AddressMode::Repeat,
            address_w:      AddressMode::Repeat,
            mip_lod_bias:   0.0,
            max_anisotropy: None,
            min_lod:        0.0,
            max_lod:        LOD_CLAMP_NONE,
            border_color:   BorderColor::OpaqueBlack,
            name:           None,
        }
    }

    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}
