use crate::types::*;
use crate::vulkan::fence::Fence;
use crate::vulkan::image::ImageCreateError;
use crate::vulkan::image_view::{ImageView, ImageViewCreateInfo, ImageViewError};
use crate::vulkan::semaphore::{BinarySemaphore, TimelineSemaphore};
use crate::{context::Context, vulkan::image::Image};

#[derive(Debug, thiserror::Error)]
pub enum FilePresenterCreateError {
    #[error("Error creating the render images")]
    ImageCreate(ImageCreateError),
    #[error("Error creating the render image views")]
    ImageViewCreate(ImageViewError),
}

#[derive(Debug, thiserror::Error)]
pub enum FilePresentError {
    #[error("Screen presenter out of date")]
    OutOfDate,
    #[error("Surface lost")]
    SurfaceLost,
    #[error("Timeout while acquiring image")]
    Timeout,
    #[error("Device lost")]
    DeviceLost,
}

impl PresenterErrorExt for FilePresentError {
    fn hint(&self) -> RecoveryHint {
        match self {
            FilePresentError::OutOfDate | FilePresentError::SurfaceLost => RecoveryHint::Recreate,
            FilePresentError::Timeout => RecoveryHint::Retry,

            FilePresentError::DeviceLost => RecoveryHint::Fatal,
        }
    }
}

#[derive(Clone, Copy)]
pub enum FilePresenterAcquireSync<'a> {
    Timeline { sem: &'a TimelineSemaphore, value: u64 },
    Fence(&'a Fence),
    Binary(&'a BinarySemaphore),
}

pub struct FilePresenterCreateInfo {
    pub extent: [u32; 2],
    pub format: ImageFormat,
    pub image_usage: ImageUsage,
    pub image_count: u32,
}

pub struct FilePresenter {
    pub(crate) images: Vec<ImageHandle>,
    pub(crate) image_views: Vec<ImageViewHandle>,
}

impl FilePresenter {
    pub fn new(context: &Context, cfg: &FilePresenterCreateInfo) -> Result<Self, FilePresenterCreateError> {
        let desc = ImageDescription {
            name: None,
            image_type: ImageType::new(ImageDimension::D2, 1),
            extent: [cfg.extent[0], cfg.extent[1], 1],
            mip_levels: 1,
            samples: SampleCount::X1,
            format: cfg.format,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: cfg.image_usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::MAPPED,
        };

        let mut images = Vec::with_capacity(cfg.image_count as usize);
        for _ in 0..cfg.image_count {
            images.push(Image::new(context, &desc).map_err(FilePresenterCreateError::ImageCreate)?);
        }

        let mut view_cfg = ImageViewCreateInfo {
            name_override: None,
            image_type_override: None,
            base_mip: 0,
            mip_count: None,
            base_layer: 0,
            layer_count: None,
        };

        let image_views = images.iter()
            .enumerate()
            .map(|(index, img)| {
                view_cfg.name_override = Some(format!("Swapchain view: {index}"));
                ImageView::new(img.clone(), context, &view_cfg).map_err(FilePresenterCreateError::ImageViewCreate)
            })
            .collect::<Result<Vec<_>, _>>()?;

        unimplemented!();

        Ok(Self { images, image_views })
    }
}

impl Presenter for FilePresenter {
    type AcquireSync<'a> = FilePresenterAcquireSync<'a> where Self: 'a;
    type Error = FilePresentError;

    fn acquire_image(&mut self, _timeout: u64, _acquire: Self::AcquireSync<'_>) -> Result<AcquiredImage, Self::Error> {
        unimplemented!()
    }

    fn present(&mut self, _img: AcquiredImage, _render_finished: &BinarySemaphore) -> Result<(), Self::Error> {
        unimplemented!()
    }
}

