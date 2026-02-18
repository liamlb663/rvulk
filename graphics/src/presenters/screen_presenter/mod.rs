use std::sync::Arc;
use crate::{types::*, vulkan::{fence::Fence, image::{Image, ImageCreateError}, image_view::{ImageView, ImageViewCreateInfo, ImageViewError}, semaphore::BinarySemaphore}};

use ash::vk;

use crate::context::Context;

mod create;

#[derive(Debug, thiserror::Error)]
pub enum ScreenPresenterCreateError {
    #[error("Error creating swapchain: {0}")]
    ErrorCreatingScreenPresenter(vk::Result),
    #[error("No valid surface")]
    NoSurface,
    #[error("Error querying surface properties")]
    SurfaceQuery(vk::Result),
    #[error("Error getting the swapchain images")]
    SurfaceImages(vk::Result),
    #[error("Error creating the swapchain images")]
    ImageCreate(ImageCreateError),
    #[error("Error creating the swapchain image views")]
    ImageViewCreate(ImageViewError),
    #[error("Chosen format not supported!: {0:?}")]
    ImageFormatNotSupported(vk::Format),
    #[error("Chosen color space not supported!: {0:?}")]
    ImageColorSpaceNotSupported(vk::ColorSpaceKHR),
    #[error("Chosen present mode not supported!: {0:?}")]
    PresentModeNotSupported(vk::PresentModeKHR),
    #[error("Chosen image usage not supported!: (supported: {0:?}, requested: {0:?})")]
    ImageUsageNotSupported(vk::ImageUsageFlags, ImageUsage),
}

#[derive(Debug, thiserror::Error)]
pub enum ScreenPresentError {
    #[error("Screen presenter out of date")]
    OutOfDate,
    #[error("Surface lost")]
    SurfaceLost,
    #[error("Timeout while acquiring image")]
    Timeout,
    #[error("Device lost")]
    DeviceLost,
    #[error("vk error: {0}")]
    Unknown(vk::Result),
}

impl PresenterErrorExt for ScreenPresentError {
    fn hint(&self) -> RecoveryHint {
        match self {
            ScreenPresentError::OutOfDate | ScreenPresentError::SurfaceLost => RecoveryHint::Recreate,
            ScreenPresentError::Timeout => RecoveryHint::Retry,

            ScreenPresentError::DeviceLost | ScreenPresentError::Unknown(_) => RecoveryHint::Fatal,
        }
    }
}
impl From<vk::Result> for ScreenPresentError {
    fn from(err: vk::Result) -> Self {
        match err {
            vk::Result::ERROR_OUT_OF_DATE_KHR => Self::OutOfDate,
            vk::Result::TIMEOUT => Self::Timeout,

            vk::Result::ERROR_SURFACE_LOST_KHR => Self::SurfaceLost,

            vk::Result::ERROR_DEVICE_LOST => Self::DeviceLost,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Copy, Clone)]
pub enum ScreenPresentAcquireSync<'a> {
    Binary(&'a BinarySemaphore),
    Fence(&'a Fence),
}

pub struct ScreenPresenterCreateInfo {
    pub sharing_mode: SwapchainSharingMode,
    pub color_mode: SwapchainColorMode,
    pub desired_image_count: Option<u32>,
    pub extent: [u32; 2],
    pub present_mode: SwapchainPresentMode,
    pub image_usage: ImageUsage,
}

#[derive(Clone, Debug, Default)]
pub struct ScreenPresenterRecreateInfo {
    pub sharing_mode: Option<SwapchainSharingMode>,
    pub color_mode: Option<SwapchainColorMode>,
    pub desired_image_count: Option<Option<u32>>,
    pub extent: Option<[u32; 2]>,
    pub present_mode: Option<SwapchainPresentMode>,
    pub image_usage: Option<ImageUsage>,
}

impl ScreenPresenterCreateInfo {
    fn merged_with(&self, new_cfg: &ScreenPresenterRecreateInfo) -> Self {
        Self {
            sharing_mode: new_cfg.sharing_mode.unwrap_or(self.sharing_mode),
            color_mode: new_cfg.color_mode.unwrap_or(self.color_mode),
            desired_image_count: new_cfg
                .desired_image_count
                .unwrap_or(self.desired_image_count),
            extent: new_cfg.extent.unwrap_or(self.extent),
            present_mode: new_cfg.present_mode.unwrap_or(self.present_mode),
            image_usage: new_cfg.image_usage.unwrap_or(self.image_usage),
        }
    }

}

#[derive(Clone)]
pub struct ScreenPresenterDescription {
    pub format: ImageFormat,
    pub color_space: ColorSpace,
    pub extent: [u32; 2],
    pub image_count: u32,
    pub present_mode: SwapchainPresentMode,
    pub sharing_mode: SwapchainSharingMode,
    pub family_indices: Vec<u32>,
    pub image_usage: ImageUsage,
}

impl From<ScreenPresenterDescription> for ImageDescription {
    fn from(value: ScreenPresenterDescription) -> Self {
        Self {
            name: None,
            image_type: ImageType::new(ImageDimension::D2, 1),
            extent: [value.extent[0], value.extent[1], 1],
            mip_levels: 1,
            samples: SampleCount::X1,
            format: value.format,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: value.image_usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
        }
    }
}

pub struct SwapchainBundle {
    pub(crate) swapchain: vk::SwapchainKHR,
    pub(crate) images: Vec<ImageHandle>,
    pub(crate) image_views: Vec<ImageViewHandle>,
}

impl SwapchainBundle {
    pub fn new(
        cfg: &ScreenPresenterCreateInfo,
        context: &Context,
        swapchain_loader: &ash::khr::swapchain::Device,
        old_swapchain: Option<vk::SwapchainKHR>,
    ) -> Result<(Self, ScreenPresenterDescription), ScreenPresenterCreateError> {
        let swapchain_desc = create::pick_swapchain_description(cfg, context)?;

        let swapchain =
            create::create_swapchain(&swapchain_desc, context, swapchain_loader, old_swapchain)?;

        let vk_images = unsafe {
            swapchain_loader
                .get_swapchain_images(swapchain)
                .map_err(ScreenPresenterCreateError::SurfaceImages)?
        };

        let mut image_desc: ImageDescription = swapchain_desc.clone().into();
        let images: Vec<ImageHandle> = vk_images.iter()
            .enumerate()
            .map(|(index, &img)| {
                image_desc.name = Some(format!("Swapchain: {index}"));
                Image::from_swapchain(context, img, index, &image_desc).map_err(ScreenPresenterCreateError::ImageCreate)
            })
            .collect::<Result<Vec<_>, _>>()?;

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
                ImageView::new(img.clone(), context, &view_cfg).map_err(ScreenPresenterCreateError::ImageViewCreate)
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok((
            Self {
                swapchain,
                images,
                image_views,
            },
            swapchain_desc
        ))
    }

    pub fn destroy(&mut self, context: &Context, swapchain_loader: &ash::khr::swapchain::Device) {
        unsafe {
            let resources = &context.resources;

            for view in self.image_views.clone() {
                let _ = resources.image_views.destroy(view, 0);
            }
            self.image_views.clear();

            if self.swapchain != vk::SwapchainKHR::null() {
                swapchain_loader.destroy_swapchain(self.swapchain, None);
                self.swapchain = vk::SwapchainKHR::null();
            }

            for image in self.images.clone() {
                let _ = resources.images.destroy(image, 0);
            }
            self.images.clear();
        }
    }
}

pub struct ScreenPresenter {
    pub(crate) bundle: SwapchainBundle,
    pub desc: ScreenPresenterDescription,
    cfg: ScreenPresenterCreateInfo,
    swapchain_loader: ash::khr::swapchain::Device,
    context: Arc<Context>,
    needs_recreate: bool,
}

impl ScreenPresenter {
    pub fn new(context: Arc<Context>, cfg: ScreenPresenterCreateInfo) -> Result<Self, ScreenPresenterCreateError> {
        let swapchain_loader = ash::khr::swapchain::Device::new(
            &context.instance.vk,
            &context.device.vk,
        );

        let (bundle, desc) =
            SwapchainBundle::new(&cfg, &context, &swapchain_loader, None)?;

        Ok(Self {
            bundle,
            desc,
            cfg,
            swapchain_loader,
            context,
            needs_recreate: false,
        })
    }

    /// Recreate the swapchain and its resources.
    ///
    /// # Safety
    ///
    /// The caller must ensure the old swapchain is no longer in use by the GPU.
    /// This typically means the device is idle or all queues referencing the
    /// old swapchain have completed execution. Calling this while the old
    /// swapchain is in use is undefined behavior.
    pub fn needs_recreate(&self) -> bool {
        self.needs_recreate
    }

    /// Recreate the swapchain and its resources.
    ///
    /// # Safety
    ///
    /// The caller must ensure the old swapchain is no longer in use by the GPU.
    /// This typically means the device is idle or all queues referencing the
    /// old swapchain have completed execution. Calling this while the old
    /// swapchain is in use is undefined behavior.
    pub unsafe fn recreate(
        &mut self,
        overrides: &ScreenPresenterRecreateInfo
    ) -> Result<(), ScreenPresenterCreateError> {
        self.cfg = self.cfg.merged_with(overrides);

        (self.bundle, self.desc) = SwapchainBundle::new(
            &self.cfg,
            &self.context,
            &self.swapchain_loader,
            Some(self.bundle.swapchain),
        )?;

        self.needs_recreate = false;

        Ok(())
    }
}

impl Presenter for ScreenPresenter {
    type AcquireSync<'a> = ScreenPresentAcquireSync<'a> where Self: 'a;
    type Error = ScreenPresentError;

    fn acquire_image(
        &mut self,
        timeout: u64,
        acquire: Self::AcquireSync<'_>,
    ) -> Result<AcquiredImage, Self::Error> {
        let (semaphore, fence) = match acquire {
            Self::AcquireSync::Binary(sema) => (sema.vk, vk::Fence::null()),
            Self::AcquireSync::Fence(fence) => (vk::Semaphore::null(), fence.vk),
        };

        let (image_index, suboptimal) = unsafe {
            self.swapchain_loader.acquire_next_image(
                self.bundle.swapchain,
                timeout,
                semaphore,
                fence,
            )
        }
        .map_err(ScreenPresentError::from)?;

        if suboptimal { self.needs_recreate = true; }

        Ok(AcquiredImage {
            index: image_index,
            image: self.bundle.images[image_index as usize],
            view: self.bundle.image_views[image_index as usize],
        })
    }

    fn present(&mut self, img: AcquiredImage, render_finished: &BinarySemaphore) -> Result<(), Self::Error> {
        let swapchains = [self.bundle.swapchain];
        let indices = [img.index];
        let wait_semaphores = [render_finished.vk];

        let present_info = vk::PresentInfoKHR::default()
            .wait_semaphores(&wait_semaphores)
            .swapchains(&swapchains)
            .image_indices(&indices);

        let present_queue = self.context.device.queues.get_queue(QueueType::Present);

        let suboptimal = unsafe {
            self.swapchain_loader
                .queue_present(present_queue.vk, &present_info)
        }
        .map_err(ScreenPresentError::from)?;

        if suboptimal {
            self.needs_recreate = true;
        }

        Ok(())
    }
}

impl Drop for ScreenPresenter {
    fn drop(&mut self) {
        self.bundle.destroy(&self.context, &self.swapchain_loader);
    }
}
