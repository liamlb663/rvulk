use ash::vk;

use crate::context::Context;
use crate::types::*;

pub struct ImageDescription {
    name: Option<String>,

    image_type: ImageType,
    extent: [u32; 3],
    mip_levels: u32,
    array_layers: u32,
    samples: SampleCount,

    format: ImageFormat,
    initial_state: ImageState,

    usage: ImageUsage,
    tiling: ImageTiling,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageDescriptionError {
    #[error("Image Extent must be non-zero")]
    ExtentContainsZero,
    #[error("Mip Levels must be non-zero: {0}")]
    ZeroMipLevels(u32),
    #[error("Array Layers must be non-zero: {0}")]
    ZeroArrayLayers(u32),
    #[error("Array Layers invalid for it's image_type: {0}")]
    InvalidArrayLayers(u32),
}

#[derive(Debug, thiserror::Error)]
pub enum ImageCreateError {
    #[error("Error with Image Description: {0}")]
    ImageDescriptionError(ImageDescriptionError)
}

pub struct Image {
}

impl Image {
    pub fn new(context: &Context, cfg: &ImageDescription) -> Result<Self, ImageCreateError> {
        if cfg.extent.iter().any(|e| *e == 0) {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ExtentContainsZero)
            )
        }
        if cfg.mip_levels == 0 {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ZeroMipLevels(cfg.mip_levels))
            );
        }
        if cfg.array_layers == 0 {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ZeroArrayLayers(cfg.array_layers))
            );
        }

        if cfg.array_layers < cfg.image_type.min_array_layers() {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::InvalidArrayLayers(cfg.array_layers))
            );
        }

        let vk_extent = vk::Extent3D {
            width: cfg.extent[0],
            height: cfg.extent[1],
            depth: cfg.extent[2],
        };

        let mut image_info = vk::ImageCreateInfo::default()
            .image_type(cfg.image_type.vk_image_type())
            .format(cfg.format.into())
            .extent(vk_extent)
            .mip_levels(cfg.mip_levels)
            .array_layers(cfg.array_layers)
            .samples(cfg.samples.into())
            .tiling(cfg.tiling.into())
            .usage(cfg.usage.into())
            .flags(cfg.image_type.vk_create_flags())
            .initial_layout(cfg.initial_state.into())
            .sharing_mode(ash::vk::SharingMode::EXCLUSIVE);

        let mut alloc_info = vk_mem::AllocationCreateInfo {
            usage: Memory
            ..Default::default()
        };

        Ok(Self {})
    }
}

impl Drop for Image {
    fn drop(&mut self) {
    }
}

