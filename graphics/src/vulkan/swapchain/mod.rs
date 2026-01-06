use std::sync::Arc;
use crate::types::*;

use ash::vk;

use crate::context::Context;

mod create;

#[derive(Debug, thiserror::Error)]
pub enum SwapchainCreateError {
    #[error("Error creating swapchain: {0}")]
    ErrorCreatingSwapchain(vk::Result),
    #[error("No valid surface")]
    NoSurface,
    #[error("Error querying surface properties")]
    SurfaceQuery(vk::Result),
    #[error("Surface does not support swapchain COLOR_ATTACHMENT usage: {0:?}")]
    MissingColorAttachmentUsage(vk::ImageUsageFlags),
    #[error("Error getting the swapchain images")]
    SwapchainImages(vk::Result),
    #[error("Error creating the swapchain image views")]
    ImageViewCreate(vk::Result),
    #[error("Chosen format not supported!: {0:?}")]
    ImageFormatNotSupported(vk::Format),
    #[error("Chosen color space not supported!: {0:?}")]
    ImageColorSpaceNotSupported(vk::ColorSpaceKHR),
    #[error("Chosen present mode not supported!: {0:?}")]
    PresentModeNotSupported(vk::PresentModeKHR),
}

pub struct SwapchainCreateInfo {
    pub sharing_mode: SwapchainSharingMode,
    pub color_mode: SwapchainColorMode,
    pub desired_image_count: Option<u32>,
    pub extent: [u32; 2],
    pub present_mode: SwapchainPresentMode,
}

#[derive(Clone, Debug, Default)]
pub struct SwapchainRecreateInfo {
    pub sharing_mode: Option<SwapchainSharingMode>,
    pub color_mode: Option<SwapchainColorMode>,
    pub desired_image_count: Option<Option<u32>>,
    pub extent: Option<[u32; 2]>,

    pub present_mode: Option<SwapchainPresentMode>,
}

impl SwapchainCreateInfo {
    fn merged_with(&self, new_cfg: &SwapchainRecreateInfo) -> Self {
        Self {
            sharing_mode: new_cfg.sharing_mode.unwrap_or(self.sharing_mode),
            color_mode: new_cfg.color_mode.unwrap_or(self.color_mode),
            desired_image_count: new_cfg
                .desired_image_count
                .unwrap_or(self.desired_image_count),
            extent: new_cfg.extent.unwrap_or(self.extent),
            present_mode: new_cfg.present_mode.unwrap_or(self.present_mode),
        }
    }

}

pub struct SwapchainDescription {
    pub format: ImageFormat,
    pub color_space: ColorSpace,
    pub extent: [u32; 2],
    pub image_count: u32,
    pub present_mode: SwapchainPresentMode,
    pub sharing_mode: SwapchainSharingMode,
    pub family_indices: Vec<u32>,
}

pub struct SwapchainBundle {
    pub(crate) swapchain: vk::SwapchainKHR,
    pub(crate) images: Vec<vk::Image>,
    pub(crate) image_views: Vec<vk::ImageView>,
}

impl SwapchainBundle {
    pub fn new(
        cfg: &SwapchainCreateInfo,
        context: &Context,
        swapchain_loader: &ash::khr::swapchain::Device,
        old_swapchain: Option<vk::SwapchainKHR>,
    ) -> Result<(Self, SwapchainDescription), SwapchainCreateError> {
        let swapchain_desc = create::pick_swapchain_description(cfg, context)?;

        let swapchain =
            create::create_swapchain(&swapchain_desc, context, swapchain_loader, old_swapchain)?;

        let images = unsafe {
            swapchain_loader
                .get_swapchain_images(swapchain)
                .map_err(SwapchainCreateError::SwapchainImages)?
        };

        let device = &context.device.vk;
        let mut image_views = Vec::with_capacity(images.len());

        for &image in &images {
            let view_info = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(swapchain_desc.format.into())
                .components(vk::ComponentMapping::default())
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .base_mip_level(0)
                        .level_count(1)
                        .base_array_layer(0)
                        .layer_count(1),
                );

            let view = unsafe {
                device
                    .create_image_view(&view_info, None)
                    .map_err(SwapchainCreateError::ImageViewCreate)?
            };

            image_views.push(view);
        }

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
            let device = &context.device.vk;

            for &view in &self.image_views {
                device.destroy_image_view(view, None);
            }
            self.image_views.clear();

            if self.swapchain != vk::SwapchainKHR::null() {
                swapchain_loader.destroy_swapchain(self.swapchain, None);
                self.swapchain = vk::SwapchainKHR::null();
            }

            self.images.clear();
        }
    }
}

pub struct Swapchain {
    pub bundle: SwapchainBundle,
    pub desc: SwapchainDescription,
    cfg: SwapchainCreateInfo,
    swapchain_loader: ash::khr::swapchain::Device,
    context: Arc<Context>,
}

impl Swapchain {
    pub fn new(context: Arc<Context>, cfg: SwapchainCreateInfo) -> Result<Self, SwapchainCreateError> {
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
    pub unsafe fn recreate(
        &mut self,
        overrides: &SwapchainRecreateInfo
    ) -> Result<(), SwapchainCreateError> {
        self.cfg = self.cfg.merged_with(overrides);

        (self.bundle, self.desc) = SwapchainBundle::new(
            &self.cfg,
            &self.context,
            &self.swapchain_loader,
            Some(self.bundle.swapchain),
        )?;

        Ok(())
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        self.bundle.destroy(&self.context, &self.swapchain_loader);
    }
}
