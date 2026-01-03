use std::sync::Arc;

use ash::vk;

use crate::{context::Context, types::{RequiredQueues, SharingMode}, vulkan::surface::Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwapchainSharingMode {
    Exclusive,
    Concurrent,
}

impl From<SwapchainSharingMode> for vk::SharingMode {
    fn from(value: SwapchainSharingMode) -> Self {
        match value {
            SwapchainSharingMode::Exclusive => vk::SharingMode::EXCLUSIVE,
            SwapchainSharingMode::Concurrent => vk::SharingMode::CONCURRENT,
        }
    }
}

impl From<SwapchainSharingMode> for SharingMode {
    fn from(value: SwapchainSharingMode) -> Self {
        match value {
            SwapchainSharingMode::Exclusive => SharingMode::Exclusive,
            SwapchainSharingMode::Concurrent => SharingMode::Concurrent(
                RequiredQueues::GRAPHICS | RequiredQueues::PRESENT
            ),
        }
    }
}

fn swapchain_sharing(
    context: &Context,
    requested: SwapchainSharingMode,
) -> (SwapchainSharingMode, Vec<u32>) {
    let graphics_family = context.device.queues.graphics.as_ref()
        .map(|q| q.family_info.index)
        .expect("Graphics queue not present!");
    let present_family = context.device.queues.present.as_ref()
        .map(|q| q.family_info.index);


    let needs_two_families = match present_family {
        Some(p) => p != graphics_family,
        None => false,
    };

    if !needs_two_families {
        return (SwapchainSharingMode::Exclusive, Vec::new());
    }

    match requested {
        SwapchainSharingMode::Concurrent => {
            (SwapchainSharingMode::Concurrent, vec![
                graphics_family,
                present_family.unwrap()
            ])
        }
        SwapchainSharingMode::Exclusive => (SwapchainSharingMode::Exclusive, Vec::new()),
    }
}

fn pick_composite_alpha(supported: &vk::CompositeAlphaFlagsKHR) -> vk::CompositeAlphaFlagsKHR {
    if supported.contains(vk::CompositeAlphaFlagsKHR::OPAQUE) {
        vk::CompositeAlphaFlagsKHR::OPAQUE
    } else if supported.contains(vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED) {

        vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED
    } else if supported.contains(vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED) {
        vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED
    } else {
        vk::CompositeAlphaFlagsKHR::INHERIT
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwapchainColorMode {
    Sdr8,
    Sdr10,
}

impl SwapchainColorMode {
    pub fn preferred_surface_format(self) -> (vk::Format, vk::ColorSpaceKHR) {
        match self {
            SwapchainColorMode::Sdr8 => (
                vk::Format::B8G8R8A8_UNORM,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
            SwapchainColorMode::Sdr10 => (
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
        }
    }
}

fn get_surface_capabilities(
    context: &Context,
    surface: &Surface
) -> Result<vk::SurfaceCapabilitiesKHR, SwapchainCreateError> {
    unsafe {
        surface.loader.get_physical_device_surface_capabilities(
            context.device.physical,
            surface.vk,
        )
    }.map_err(SwapchainCreateError::SurfaceQuery)
}

fn get_formats(
    context: &Context,
    surface: &Surface
) -> Result<Vec<vk::SurfaceFormatKHR>, SwapchainCreateError> {
    unsafe {
        surface.loader.get_physical_device_surface_formats(
            context.device.physical,
            surface.vk,
        )
    }.map_err(SwapchainCreateError::SurfaceQuery)
}

fn get_present_modes(
    context: &Context,
    surface: &Surface
) -> Result<Vec<vk::PresentModeKHR>, SwapchainCreateError> {
    unsafe {
        surface.loader.get_physical_device_surface_present_modes(
            context.device.physical,
            surface.vk,
        )
    }.map_err(SwapchainCreateError::SurfaceQuery)
}

fn pick_swapchain_color_mode(
    formats: &[vk::SurfaceFormatKHR],
    preference: SwapchainColorMode,
) -> SwapchainColorMode {
    // Vulkan special-case: a single UNDEFINED entry means "you can pick whatever you want".
    if formats.len() == 1 && formats[0].format == vk::Format::UNDEFINED {
        return preference;
    }

    let supports = |mode: SwapchainColorMode| {
        let (fmt, cs) = mode.preferred_surface_format();
        formats.iter().any(|sf| sf.format == fmt && sf.color_space == cs)
    };

    // Try preference first, then fall back to SDR8.
    if supports(preference) {
        preference
    } else {
        SwapchainColorMode::Sdr8
    }
}

fn pick_min_image_count(caps: &vk::SurfaceCapabilitiesKHR, desired_image_count: Option<u32>) -> u32 {
    let desired = match desired_image_count {
        Some(count) => count.max(1),
        None => caps.min_image_count, // conservative default
    };

    let mut count = desired.max(caps.min_image_count);

    // max_image_count == 0 means "no maximum"
    if caps.max_image_count != 0 {
        count = count.min(caps.max_image_count);
    }

    count
}

fn pick_swapchain_extent(
    caps: &vk::SurfaceCapabilitiesKHR,
    requested: [u32; 2],
) -> vk::Extent2D {
    if caps.current_extent.width != u32::MAX {
        return caps.current_extent;
    }

    vk::Extent2D {
        width: requested[0].clamp(
            caps.min_image_extent.width,
            caps.max_image_extent.width,
        ),
        height: requested[1].clamp(
            caps.min_image_extent.height,
            caps.max_image_extent.height,
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwapchainPresentMode {
    Fifo,
    Mailbox,
    Immediate,
    RelaxedFifo,
}

impl From<SwapchainPresentMode> for vk::PresentModeKHR {
    fn from(mode: SwapchainPresentMode) -> Self {
        match mode {
            SwapchainPresentMode::Fifo => vk::PresentModeKHR::FIFO,
            SwapchainPresentMode::Mailbox => vk::PresentModeKHR::MAILBOX,
            SwapchainPresentMode::Immediate => vk::PresentModeKHR::IMMEDIATE,
            SwapchainPresentMode::RelaxedFifo => vk::PresentModeKHR::FIFO_RELAXED,
        }
    }
}

fn pick_present_mode(
    available: &[vk::PresentModeKHR],
    preferred: SwapchainPresentMode,
) -> vk::PresentModeKHR {
    let preferred_vk: vk::PresentModeKHR = preferred.into();

    if available.contains(&preferred_vk) {
        preferred_vk
    } else {
        vk::PresentModeKHR::FIFO
    }
}

fn require_color_attachment_usage(
    caps: &vk::SurfaceCapabilitiesKHR,
) -> Result<vk::ImageUsageFlags, SwapchainCreateError> {
    let supported = caps.supported_usage_flags;

    if !supported.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
        return Err(SwapchainCreateError::MissingColorAttachmentUsage(supported));
    }

    // Request exactly what we need for the present pass.
    Ok(vk::ImageUsageFlags::COLOR_ATTACHMENT)
}

fn create_swapchain(
    context: &Arc<Context>,
    swapchain_loader: &ash::khr::swapchain::Device,
    cfg: &SwapchainCreateInfo,
    old_swapchain: Option<vk::SwapchainKHR>,
) -> Result<(vk::SwapchainKHR, SwapchainSharingMode), SwapchainCreateError> {
    let surface = context
        .surface
        .as_ref()
        .ok_or(SwapchainCreateError::NoSurface)?;

    let caps = get_surface_capabilities(context, surface)?;
    let formats = get_formats(context, surface)?;
    let present_modes = get_present_modes(context, surface)?;

    let (sharing_mode, family_indices) = swapchain_sharing(context, cfg.sharing_mode);
    let image_usage = require_color_attachment_usage(&caps)?;
    let (image_format, image_color_space) =
        pick_swapchain_color_mode(&formats, cfg.color_mode).preferred_surface_format();

    let mut swapchain_info = vk::SwapchainCreateInfoKHR::default()
        .flags(vk::SwapchainCreateFlagsKHR::empty())
        .surface(surface.vk)
        .min_image_count(pick_min_image_count(&caps, cfg.desired_image_count))
        .image_format(image_format)
        .image_color_space(image_color_space)
        .image_extent(pick_swapchain_extent(&caps, cfg.extent))
        .image_array_layers(1)
        .image_usage(image_usage)
        .image_sharing_mode(sharing_mode.into())
        .queue_family_indices(family_indices.as_slice())
        .pre_transform(caps.current_transform)
        .composite_alpha(pick_composite_alpha(&caps.supported_composite_alpha))
        .present_mode(pick_present_mode(&present_modes, cfg.present_mode))
        .clipped(true);

    // Important for recreation
    if let Some(old) = old_swapchain {
        swapchain_info = swapchain_info.old_swapchain(old);
    }

    let swapchain = unsafe { swapchain_loader.create_swapchain(&swapchain_info, None) }
        .map_err(SwapchainCreateError::ErrorCreatingSwapchain)?;

    Ok((swapchain, sharing_mode))
}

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
}

pub struct SwapchainCreateInfo {
    pub sharing_mode: SwapchainSharingMode,
    pub color_mode: SwapchainColorMode,
    pub desired_image_count: Option<u32>,
    pub extent: [u32; 2],
    pub present_mode: SwapchainPresentMode,
}

pub struct SwapchainBundle {
    pub swapchain: vk::SwapchainKHR,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub images: Vec<vk::Image>,
    pub image_views: Vec<vk::ImageView>,
    swapchain_loader: ash::khr::swapchain::Device,
    context: Arc<Context>,
}

impl SwapchainBundle {
    pub fn new(
        context: Arc<Context>,
        swapchain_loader: ash::khr::swapchain::Device,
        cfg: SwapchainCreateInfo,
        old_swapchain: Option<vk::SwapchainKHR>,
    ) -> Result<(Self, SwapchainSharingMode), SwapchainCreateError> {
        let (swapchain, sharing_mode) =
            create_swapchain(&context, &swapchain_loader, &cfg, old_swapchain)?;

        let surface = context
            .surface
            .as_ref()
            .ok_or(SwapchainCreateError::NoSurface)?;

        let caps = get_surface_capabilities(&context, surface)?;
        let formats = get_formats(&context, surface)?;

        let (format, _color_space) =
            pick_swapchain_color_mode(&formats, cfg.color_mode).preferred_surface_format();

        let extent = pick_swapchain_extent(&caps, cfg.extent);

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
                .format(format)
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
                format,
                extent,
                images,
                image_views,
                swapchain_loader,
                context,
            },
            sharing_mode,
        ))
    }

    pub fn recreate(
        &mut self,
        cfg: SwapchainCreateInfo,
    ) -> Result<SwapchainSharingMode, SwapchainCreateError> {
        let (new_bundle, sharing_mode) = Self::new(
            Arc::clone(&self.context),
            self.swapchain_loader.clone(),
            cfg,
            Some(self.swapchain),
        )?;

        *self = new_bundle;

        Ok(sharing_mode)
    }
}

impl Drop for SwapchainBundle {
    fn drop(&mut self) {
        unsafe {
            let device = &self.context.device.vk;

            for &view in &self.image_views {
                device.destroy_image_view(view, None);
            }
            self.image_views.clear();

            if self.swapchain != vk::SwapchainKHR::null() {
                self.swapchain_loader.destroy_swapchain(self.swapchain, None);
                self.swapchain = vk::SwapchainKHR::null();
            }

            self.images.clear();
        }
    }
}

pub struct Swapchain {
    pub bundle: SwapchainBundle,
    pub sharing_mode: SharingMode,
}

impl Swapchain {
    pub fn new(context: Arc<Context>, cfg: SwapchainCreateInfo) -> Result<Self, SwapchainCreateError> {
        let swapchain_loader = ash::khr::swapchain::Device::new(
            &context.instance.vk,
            &context.device.vk,
        );

        let (bundle, sharing_mode) =
            SwapchainBundle::new(context, swapchain_loader, cfg, None)?;

        Ok(Self {
            bundle,
            sharing_mode: sharing_mode.into(),
        })
    }
}

