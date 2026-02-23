use crate::types::*;
use crate::vulkan::fence::{Fence, FenceError};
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
    #[error("Error creating the render image fences")]
    FenceCreateError(FenceError),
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

struct FrameResources {
    image: ImageHandle,
    image_view: ImageViewHandle,
    copy_finished: Fence,
    image_available: Fence,
}

impl FrameResources {
    fn new(
        context: &Context,
        cfg: &FilePresenterCreateInfo,
        index: u32,
    ) -> Result<Self, FilePresenterCreateError> {
        let desc = ImageDescription {
            name: Some(format!("File Presenter Image: {index}")),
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

        let image = Image::new(context, &desc).map_err(FilePresenterCreateError::ImageCreate)?;

        let view_cfg = ImageViewCreateInfo {
            name_override: Some(format!("File Presenter View: {index}")),
            image_type_override: None,
            base_mip: 0,
            mip_count: None,
            base_layer: 0,
            layer_count: None,
        };

        let image_view = ImageView::new(image.clone(), context, &view_cfg).map_err(FilePresenterCreateError::ImageViewCreate)?;

        let copy_name = format!("File Presenter Copy Fence: {index}");
        let copy_finished = Fence::new(context, Some(&copy_name)).map_err(FilePresenterCreateError::FenceCreateError)?;

        let image_name = format!("File Presenter Image Fence: {index}");
        let image_available = Fence::new(context, Some(&image_name)).map_err(FilePresenterCreateError::FenceCreateError)?;

        Ok(Self { image, image_view, copy_finished, image_available })
    }
}

pub struct FilePresenter {
    frame_resources: Vec<FrameResources>,
    next_index: u32,
}

impl FilePresenter {
    pub fn new(context: &Context, cfg: &FilePresenterCreateInfo) -> Result<Self, FilePresenterCreateError> {
        let mut frames = Vec::with_capacity(cfg.image_count as usize);
        for i in 0..cfg.image_count {
            frames.push(FrameResources::new(context, cfg, i)?);
        }

        Ok(Self {
            frame_resources: frames,
            next_index: 0
        })
    }
}

impl Presenter for FilePresenter {
    type AcquireSync<'a> = FilePresenterAcquireSync<'a> where Self: 'a;
    type Error = FilePresentError;

    fn acquire_image(&mut self, _timeout: u64, _acquire: Self::AcquireSync<'_>) -> Result<AcquiredImage, Self::Error> {
        let index = self.next_index;
        let frame = &self.frame_resources[index as usize];
        self.next_index += 1;

        let output = AcquiredImage {
            index,
            image: frame.image,
            view: frame.image_view,
        };

        unimplemented!()
    }

    fn present(&mut self, img: AcquiredImage, render_finished: &BinarySemaphore) -> Result<(), Self::Error> {
        let frame = &self.frame_resources[img.index as usize];


        unimplemented!()
    }
}

