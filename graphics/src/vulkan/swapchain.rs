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
    let graphics_family = context.device.queues.graphics.as_ref().map(|q| q.family_info.index)
        .expect("Graphics queue not present!");
    let present_family = context.device.queues.present.as_ref().map(|q| q.family_info.index);


    let needs_two_families = match present_family {
        Some(p) => p != graphics_family,
        None => false,
    };

    if !needs_two_families {
        return (SwapchainSharingMode::Exclusive, Vec::new());
    }

    match requested {
        SwapchainSharingMode::Concurrent => {
            (SwapchainSharingMode::Concurrent, vec![graphics_family, present_family.unwrap()])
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

fn get_surface_capabilities(context: &Context, surface: &Surface) -> Result<vk::SurfaceCapabilitiesKHR, SwapchainCreateError> {
    unsafe {
        surface.loader.get_physical_device_surface_capabilities(
            context.device.physical,
            surface.vk,
        )
    }.map_err(SwapchainCreateError::SurfaceQuery)
}

fn get_formats(context: &Context, surface: &Surface) -> Result<Vec<vk::SurfaceFormatKHR>, SwapchainCreateError> {
    unsafe {
        surface.loader.get_physical_device_surface_formats(
            context.device.physical,
            surface.vk,
        )
    }.map_err(SwapchainCreateError::SurfaceQuery)
}

fn get_present_modes(context: &Context, surface: &Surface) -> Result<Vec<vk::PresentModeKHR>, SwapchainCreateError> {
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

fn pick_min_image_count(caps: &vk::SurfaceCapabilitiesKHR, frames_in_flight: u32) -> u32 {
    let desired = frames_in_flight.max(0).saturating_add(1);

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
}

pub struct SwapchainCreateInfo {
    pub sharing_mode: SwapchainSharingMode,
    pub color_mode: SwapchainColorMode,
    pub frames_in_flight: u32,
    pub extent: [u32; 2],
    pub present_mode: SwapchainPresentMode,
}

pub struct Swapchain {
    pub(crate) _vk: vk::SwapchainKHR,
    _sharing_mode: SharingMode,
    _context: Arc<Context>,
}

impl Swapchain {
    pub fn new(context: Arc<Context>, cfg: SwapchainCreateInfo) -> Result<Self, SwapchainCreateError> {
        let swapchain_loader = ash::khr::swapchain::Device::new(
            &context.instance.vk,
            &context.device.vk
        );

        let surface = context.surface.as_ref().ok_or(SwapchainCreateError::NoSurface)?;
        let caps = get_surface_capabilities(&context, &surface)?;
        let formats = get_formats(&context, &surface)?;
        let present_modes = get_present_modes(&context, &surface)?;

        let (sharing_mode, family_indices) = swapchain_sharing(&context, cfg.sharing_mode);
        let (image_format, image_color_space) = pick_swapchain_color_mode(&formats, cfg.color_mode).preferred_surface_format();
        let image_usage = require_color_attachment_usage(&caps)?;

        let swapchain_info = vk::SwapchainCreateInfoKHR::default()
            .image_format(image_format)
            .flags(vk::SwapchainCreateFlagsKHR::empty())
            .image_color_space(image_color_space)
            .image_sharing_mode(sharing_mode.into())
            .queue_family_indices(family_indices.as_slice())
            .image_array_layers(1)
            .min_image_count(pick_min_image_count(&caps, cfg.frames_in_flight))
            .pre_transform(caps.current_transform)
            .composite_alpha(pick_composite_alpha(&caps.supported_composite_alpha))
            .image_extent(pick_swapchain_extent(&caps, cfg.extent))
            .present_mode(pick_present_mode(&present_modes, cfg.present_mode))
            .image_usage(image_usage)
            .clipped(true)
            .surface(surface.vk);

        let swapchain = unsafe {
            swapchain_loader.create_swapchain(&swapchain_info, None)
        }.map_err(SwapchainCreateError::ErrorCreatingSwapchain)?;


        Ok(Self{
            _vk: swapchain,
            _sharing_mode: sharing_mode.into(),
            _context: context,
        })
    }
}
