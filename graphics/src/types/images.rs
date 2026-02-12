use std::ptr::NonNull;

use ash::vk;
use bitflags::bitflags;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageLayout {
    Undefined,
    General,
    CopySrc,
    CopyDst,
    Preinitialized,
    ReadOnly,
    Attachment,
    LocalRead,
    Present,
}

impl From<ImageLayout> for vk::ImageLayout {
    fn from(s: ImageLayout) -> Self {
        match s {
            ImageLayout::Undefined       => vk::ImageLayout::UNDEFINED,
            ImageLayout::General         => vk::ImageLayout::GENERAL,
            ImageLayout::CopySrc         => vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            ImageLayout::CopyDst         => vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            ImageLayout::Preinitialized  => vk::ImageLayout::PREINITIALIZED,
            ImageLayout::ReadOnly        => vk::ImageLayout::READ_ONLY_OPTIMAL,
            ImageLayout::Attachment      => vk::ImageLayout::ATTACHMENT_OPTIMAL,
            ImageLayout::LocalRead       => vk::ImageLayout::RENDERING_LOCAL_READ_KHR,
            ImageLayout::Present         => vk::ImageLayout::PRESENT_SRC_KHR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    // Common color
    R8Unorm,
    R8G8Unorm,
    R8G8B8A8Unorm,
    R8G8B8A8Srgb,
    B8G8R8A8Unorm,
    B8G8R8A8Srgb,

    R16G16B16A16Sfloat,
    R32G32B32A32Sfloat,

    // Depth / stencil
    D16Unorm,
    D32Sfloat,
    D24UnormS8Uint,
    D32SfloatS8Uint,

    // Compressed examples
    Bc1RgbaUnorm,
    Bc1RgbaSrgb,
    Bc3Unorm,
    Bc3Srgb,
    Bc7Unorm,
    Bc7Srgb,
}

impl From<ImageFormat> for vk::Format {
    fn from(f: ImageFormat) -> Self {
        match f {
            ImageFormat::R8Unorm => vk::Format::R8_UNORM,
            ImageFormat::R8G8Unorm => vk::Format::R8G8_UNORM,
            ImageFormat::R8G8B8A8Unorm => vk::Format::R8G8B8A8_UNORM,
            ImageFormat::R8G8B8A8Srgb => vk::Format::R8G8B8A8_SRGB,
            ImageFormat::B8G8R8A8Unorm => vk::Format::B8G8R8A8_UNORM,
            ImageFormat::B8G8R8A8Srgb => vk::Format::B8G8R8A8_SRGB,
 
            ImageFormat::R16G16B16A16Sfloat => vk::Format::R16G16B16A16_SFLOAT,
            ImageFormat::R32G32B32A32Sfloat => vk::Format::R32G32B32A32_SFLOAT,
 
            ImageFormat::D16Unorm => vk::Format::D16_UNORM,
            ImageFormat::D32Sfloat => vk::Format::D32_SFLOAT,
            ImageFormat::D24UnormS8Uint => vk::Format::D24_UNORM_S8_UINT,
            ImageFormat::D32SfloatS8Uint => vk::Format::D32_SFLOAT_S8_UINT,
 
            ImageFormat::Bc1RgbaUnorm => vk::Format::BC1_RGBA_UNORM_BLOCK,
            ImageFormat::Bc1RgbaSrgb => vk::Format::BC1_RGBA_SRGB_BLOCK,
            ImageFormat::Bc3Unorm => vk::Format::BC3_UNORM_BLOCK,
            ImageFormat::Bc3Srgb => vk::Format::BC3_SRGB_BLOCK,
            ImageFormat::Bc7Unorm => vk::Format::BC7_UNORM_BLOCK,
            ImageFormat::Bc7Srgb => vk::Format::BC7_SRGB_BLOCK,
        }
    }
} 

impl ImageFormat {
    pub(crate) fn vk_aspect_flags(self) -> vk::ImageAspectFlags {
        match self {
            // ----- Color formats -----
            ImageFormat::R8Unorm
            | ImageFormat::R8G8Unorm
            | ImageFormat::R8G8B8A8Unorm
            | ImageFormat::R8G8B8A8Srgb
            | ImageFormat::B8G8R8A8Unorm
            | ImageFormat::B8G8R8A8Srgb
            | ImageFormat::R16G16B16A16Sfloat
            | ImageFormat::R32G32B32A32Sfloat
            | ImageFormat::Bc1RgbaUnorm
            | ImageFormat::Bc1RgbaSrgb
            | ImageFormat::Bc3Unorm
            | ImageFormat::Bc3Srgb
            | ImageFormat::Bc7Unorm

            | ImageFormat::Bc7Srgb => vk::ImageAspectFlags::COLOR,

            // ----- Depth-only -----
            ImageFormat::D16Unorm
            | ImageFormat::D32Sfloat => vk::ImageAspectFlags::DEPTH,

            // ----- Depth + stencil -----
            ImageFormat::D24UnormS8Uint
            | ImageFormat::D32SfloatS8Uint => {
                vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
            }
        }
    }
}

impl TryFrom<vk::Format> for ImageFormat {
    type Error = ();

    fn try_from(f: vk::Format) -> Result<Self, Self::Error> {
        match f {
            vk::Format::R8_UNORM => Ok(ImageFormat::R8Unorm),
            vk::Format::R8G8_UNORM => Ok(ImageFormat::R8G8Unorm),
            vk::Format::R8G8B8A8_UNORM => Ok(ImageFormat::R8G8B8A8Unorm),
            vk::Format::R8G8B8A8_SRGB => Ok(ImageFormat::R8G8B8A8Srgb),
            vk::Format::B8G8R8A8_UNORM => Ok(ImageFormat::B8G8R8A8Unorm),
            vk::Format::B8G8R8A8_SRGB => Ok(ImageFormat::B8G8R8A8Srgb),

            vk::Format::R16G16B16A16_SFLOAT => Ok(ImageFormat::R16G16B16A16Sfloat),
            vk::Format::R32G32B32A32_SFLOAT => Ok(ImageFormat::R32G32B32A32Sfloat),

            vk::Format::D16_UNORM => Ok(ImageFormat::D16Unorm),
            vk::Format::D32_SFLOAT => Ok(ImageFormat::D32Sfloat),
            vk::Format::D24_UNORM_S8_UINT => Ok(ImageFormat::D24UnormS8Uint),
            vk::Format::D32_SFLOAT_S8_UINT => Ok(ImageFormat::D32SfloatS8Uint),


            vk::Format::BC1_RGBA_UNORM_BLOCK => Ok(ImageFormat::Bc1RgbaUnorm),
            vk::Format::BC1_RGBA_SRGB_BLOCK => Ok(ImageFormat::Bc1RgbaSrgb),
            vk::Format::BC3_UNORM_BLOCK => Ok(ImageFormat::Bc3Unorm),
            vk::Format::BC3_SRGB_BLOCK => Ok(ImageFormat::Bc3Srgb),
            vk::Format::BC7_UNORM_BLOCK => Ok(ImageFormat::Bc7Unorm),
            vk::Format::BC7_SRGB_BLOCK => Ok(ImageFormat::Bc7Srgb),

            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SampleCount {
    X1,
    X2,
    X4,
    X8,
    X16,
    X32,
    X64,
}

impl From<SampleCount> for vk::SampleCountFlags {
    fn from(s: SampleCount) -> Self {
        match s {
            SampleCount::X1 => vk::SampleCountFlags::TYPE_1,
            SampleCount::X2 => vk::SampleCountFlags::TYPE_2,
            SampleCount::X4 => vk::SampleCountFlags::TYPE_4,
            SampleCount::X8 => vk::SampleCountFlags::TYPE_8,
            SampleCount::X16 => vk::SampleCountFlags::TYPE_16,
            SampleCount::X32 => vk::SampleCountFlags::TYPE_32,
            SampleCount::X64 => vk::SampleCountFlags::TYPE_64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageDimension {
    D1,
    D2,
    D3,
    Cube,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageType {
    pub dimension: ImageDimension,
    pub size: u32,
}

impl ImageType {
    pub fn new(dimension: ImageDimension, size: u32) -> Self {
        Self {
            dimension,
            size,
        }
    }

    pub(crate) fn vk_image_type(self) -> vk::ImageType {
        match self.dimension {
            ImageDimension::D1 => vk::ImageType::TYPE_1D,
            ImageDimension::D2 | ImageDimension::Cube => {
                vk::ImageType::TYPE_2D
            }
            ImageDimension::D3 => vk::ImageType::TYPE_3D,
        }
    }

    pub(crate) fn vk_default_view_type(self) -> vk::ImageViewType {
        match (self.dimension, self.size) {
            (ImageDimension::D1, 1) => vk::ImageViewType::TYPE_1D,
            (ImageDimension::D1, _) => vk::ImageViewType::TYPE_1D_ARRAY,

            (ImageDimension::D2, 1) => vk::ImageViewType::TYPE_2D,
            (ImageDimension::D2, _) => vk::ImageViewType::TYPE_2D_ARRAY,

            (ImageDimension::D3, _) => vk::ImageViewType::TYPE_3D,

            (ImageDimension::Cube, 1) => vk::ImageViewType::CUBE,
            (ImageDimension::Cube, _) => vk::ImageViewType::CUBE_ARRAY,
        }
    }

    pub(crate) fn vk_create_flags(self) -> vk::ImageCreateFlags {
        match self.dimension {
            ImageDimension::Cube => vk::ImageCreateFlags::CUBE_COMPATIBLE,
            _ => vk::ImageCreateFlags::empty(),
        }
    }

    pub fn num_layers(self) -> u32 {
        match self.dimension {
            ImageDimension::Cube => 6 * self.size,
            _ => 1 * self.size,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageTiling {
    Optimal,
    Linear,
}

impl From<ImageTiling> for vk::ImageTiling {
    fn from(t: ImageTiling) -> Self {
        match t {
            ImageTiling::Optimal => vk::ImageTiling::OPTIMAL,
            ImageTiling::Linear => vk::ImageTiling::LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aspect {
    Color,
    Depth,
    Stencil,
    DepthStencil,
}

impl From<Aspect> for vk::ImageAspectFlags {
    fn from(a: Aspect) -> Self {
        match a {
            Aspect::Color => vk::ImageAspectFlags::COLOR,
            Aspect::Depth => vk::ImageAspectFlags::DEPTH,
            Aspect::Stencil => vk::ImageAspectFlags::STENCIL,
            Aspect::DepthStencil => vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
        }
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct ImageUsage: u32 {
        const NONE              = 0;
        const COPY_SRC          = 1 << 0;
        const COPY_DST          = 1 << 1;
        const SAMPLED           = 1 << 2;
        const STORAGE           = 1 << 3;
        const COLOR_TARGET      = 1 << 4;
        const DEPTH_TARGET      = 1 << 5;
        const INPUT_ATTACHMENT  = 1 << 6;
        const TRANSIENT         = 1 << 7;
    }
}

impl From<ImageUsage> for vk::ImageUsageFlags {
    fn from(u: ImageUsage) -> Self {
        let mut out = vk::ImageUsageFlags::empty();
        if u.contains(ImageUsage::COPY_SRC)         { out |= vk::ImageUsageFlags::TRANSFER_SRC; }
        if u.contains(ImageUsage::COPY_DST)         { out |= vk::ImageUsageFlags::TRANSFER_DST; }
        if u.contains(ImageUsage::SAMPLED)          { out |= vk::ImageUsageFlags::SAMPLED; }
        if u.contains(ImageUsage::STORAGE)          { out |= vk::ImageUsageFlags::STORAGE; }
        if u.contains(ImageUsage::COLOR_TARGET)     { out |= vk::ImageUsageFlags::COLOR_ATTACHMENT; }
        if u.contains(ImageUsage::DEPTH_TARGET)     { out |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT; }
        if u.contains(ImageUsage::INPUT_ATTACHMENT) { out |= vk::ImageUsageFlags::INPUT_ATTACHMENT; }
        if u.contains(ImageUsage::TRANSIENT)        { out |= vk::ImageUsageFlags::TRANSIENT_ATTACHMENT; }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageDescription {
    pub name: Option<String>,

    pub image_type: ImageType,
    pub extent: [u32; 3],
    pub mip_levels: u32,
    pub samples: SampleCount,

    pub format: ImageFormat,
    pub tiling: ImageTiling,
    pub initial_layout: ImageLayout,

    pub image_usage: ImageUsage,
    pub memory_usage: MemoryUsage,
    pub memory_flags: MemoryFlags,
}

#[derive(Clone, Copy, Debug)]
pub struct ImageMemoryInfo {
    pub size: u64,
    pub offset: u64,
    pub is_mapped: bool,
    pub is_mappable: bool,
    pub is_coherent: bool,
    pub(crate) mapped_ptr: Option<NonNull<u8>>,
}

pub struct OwnedImageBacking {
    pub(crate) allocation: vk_mem::Allocation,
    pub(crate) memory_description: ImageMemoryInfo,
}

pub struct SwapchainImageBacking {
    pub image_index: u32,
}

pub enum ImageBacking {
    Owned(OwnedImageBacking),
    Swapchain(SwapchainImageBacking),

}

#[derive(Debug)]
pub enum ImageBackingError {
    NotOwned,
    NotSwapchain,
}

impl ImageBacking {
    pub fn as_owned(&self) -> Result<&OwnedImageBacking, ImageBackingError> {
        match self {
            ImageBacking::Owned(owned) => Ok(owned),
            _ => Err(ImageBackingError::NotOwned),
        }
    }

    pub fn as_owned_mut(&mut self) -> Result<&mut OwnedImageBacking, ImageBackingError> {
        match self {
            ImageBacking::Owned(owned) => Ok(owned),
            _ => Err(ImageBackingError::NotOwned),
        }
    }

    pub fn as_swapchain(&self) -> Result<&SwapchainImageBacking, ImageBackingError> {
        match self {
            ImageBacking::Swapchain(sc) => Ok(sc),
            _ => Err(ImageBackingError::NotSwapchain),
        }
    }
}

