use super::{vk, ScreenPresenterCreateError, PresenterColorMode, SwapchainPresentMode, ImageUsage, ScreenPresenterCreateInfo, ScreenPresenterDescription};

use crate::{context::Context, core::device::surface::Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PresenterSharingMode {
    Exclusive,
    Concurrent,
}

impl From<PresenterSharingMode> for vk::SharingMode {
    fn from(value: PresenterSharingMode) -> Self {
        match value {
            PresenterSharingMode::Exclusive => vk::SharingMode::EXCLUSIVE,
            PresenterSharingMode::Concurrent => vk::SharingMode::CONCURRENT,
        }
    }
}

fn swapchain_sharing(
    context: &Context,
    requested: PresenterSharingMode,
) -> (PresenterSharingMode, Vec<u32>) {
    let graphics_family = context.device.queues.graphics.family_info.index;
    let present_family = context.device.queues.present.as_ref()
        .map(|q| q.family_info.index);

    let Some(present_family) = present_family.filter(|&p| p != graphics_family) else {
        return (PresenterSharingMode::Exclusive, Vec::new());
    };

    match requested {
        PresenterSharingMode::Concurrent => {
            (PresenterSharingMode::Concurrent, vec![graphics_family, present_family])
        }
        PresenterSharingMode::Exclusive => (PresenterSharingMode::Exclusive, Vec::new()),
    }
}

fn pick_composite_alpha(supported: vk::CompositeAlphaFlagsKHR) -> vk::CompositeAlphaFlagsKHR {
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

fn get_surface_capabilities(
    context: &Context,
    surface: &Surface
) -> Result<vk::SurfaceCapabilitiesKHR, ScreenPresenterCreateError> {
    // SAFETY: the physical device and surface both come from the same live instance.
    unsafe {
        surface.loader.get_physical_device_surface_capabilities(
            context.device.physical,
            surface.vk,
        )
    }.map_err(ScreenPresenterCreateError::SurfaceQuery)
}

fn get_formats(
    context: &Context,
    surface: &Surface
) -> Result<Vec<vk::SurfaceFormatKHR>, ScreenPresenterCreateError> {
    // SAFETY: the physical device and surface both come from the same live instance.
    unsafe {
        surface.loader.get_physical_device_surface_formats(
            context.device.physical,
            surface.vk,
        )
    }.map_err(ScreenPresenterCreateError::SurfaceQuery)
}

fn get_present_modes(
    context: &Context,
    surface: &Surface
) -> Result<Vec<vk::PresentModeKHR>, ScreenPresenterCreateError> {
    // SAFETY: the physical device and surface both come from the same live instance.
    unsafe {
        surface.loader.get_physical_device_surface_present_modes(
            context.device.physical,
            surface.vk,
        )
    }.map_err(ScreenPresenterCreateError::SurfaceQuery)
}

fn pick_swapchain_color_mode(
    formats: &[vk::SurfaceFormatKHR],
    preference: PresenterColorMode,
) -> PresenterColorMode {
    // Vulkan special-case: a single UNDEFINED entry means "you can pick whatever you want".
    if formats.len() == 1 && formats[0].format == vk::Format::UNDEFINED {
        return preference;
    }

    let supports = |mode: PresenterColorMode| {
        let (fmt, cs) = mode.preferred_surface_format();
        formats.iter().any(|sf| sf.format == fmt.into() && sf.color_space == cs.into())
    };

    // Try preference first, then fall back to SDR8.
    if supports(preference) {
        preference
    } else {
        PresenterColorMode::Sdr8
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

// For extent
fn slice_to_extent(value: [u32; 2]) -> vk::Extent2D {
    vk::Extent2D {
        width: value[0],
        height: value[1],

    }
}

fn extent_to_slice(value: vk::Extent2D) -> [u32; 2] {
    [value.width, value.height]
}

fn pick_swapchain_extent(
    caps: &vk::SurfaceCapabilitiesKHR,
    requested: [u32; 2],
) -> [u32; 2] {
    if caps.current_extent.width != u32::MAX {
        return extent_to_slice(caps.current_extent);
    }

    [
        requested[0].clamp(
            caps.min_image_extent.width,
            caps.max_image_extent.width,
        ),
        requested[1].clamp(
            caps.min_image_extent.height,
            caps.max_image_extent.height,
        ),
    ]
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

fn check_image_usage_flags(
    caps: &vk::SurfaceCapabilitiesKHR,
    requested_usage: ImageUsage,
) -> Result<ImageUsage, ScreenPresenterCreateError> {
    let supported = caps.supported_usage_flags;

    let vk_usage: vk::ImageUsageFlags = requested_usage.into();

    if !supported.contains(vk_usage) {
        return Err(ScreenPresenterCreateError::ImageUsageNotSupported(supported, requested_usage));
    }

    // Request exactly what we need for the present pass.
    Ok(requested_usage)
}

pub fn pick_swapchain_description(cfg: &ScreenPresenterCreateInfo, context: &Context) -> Result<ScreenPresenterDescription, ScreenPresenterCreateError> {
    let surface = context
        .surface
        .as_ref()
        .ok_or(ScreenPresenterCreateError::NoSurface)?;

    let formats = get_formats(context, surface)?;
    let (format, color_space) = {
        let (format, color_space) = pick_swapchain_color_mode(&formats, cfg.color_mode)
            .preferred_surface_format();

        Ok((format, color_space))
    }?;

    let caps = get_surface_capabilities(context, surface)?;
    let extent = pick_swapchain_extent(&caps, cfg.extent);

    if extent[0] == 0 || extent[1] == 0 {
        return Err(ScreenPresenterCreateError::SurfaceSuspended);
    }

    let image_count = pick_min_image_count(&caps, cfg.desired_image_count);

    let (_sharing_mode, family_indices) = swapchain_sharing(context, PresenterSharingMode::Concurrent);

    let present_mode = {
        let present_modes = get_present_modes(context, surface)?;
        let present_mode = pick_present_mode(&present_modes, cfg.present_mode);
        SwapchainPresentMode::try_from(present_mode).map_err(|()| ScreenPresenterCreateError::PresentModeNotSupported(present_mode))?
    };

    let image_usage = check_image_usage_flags(&caps, cfg.image_usage)?;

    Ok(ScreenPresenterDescription { format, color_space, extent, image_count, present_mode, family_indices, image_usage })
}

pub fn create_swapchain(
    desc: &mut ScreenPresenterDescription,
    cfg: &ScreenPresenterCreateInfo,
    context: &Context,
    swapchain_loader: &ash::khr::swapchain::Device,
    old_swapchain: Option<vk::SwapchainKHR>,
) -> Result<vk::SwapchainKHR, ScreenPresenterCreateError> {
    let surface = context
        .surface
        .as_ref()
        .ok_or(ScreenPresenterCreateError::NoSurface)?;

    let caps = get_surface_capabilities(context, surface)?;
    desc.extent = pick_swapchain_extent(&caps, cfg.extent);
    if desc.extent[0] == 0 || desc.extent[1] == 0 {
        return Err(ScreenPresenterCreateError::SurfaceSuspended);
    }

    let mut swapchain_info = vk::SwapchainCreateInfoKHR::default()
        .flags(vk::SwapchainCreateFlagsKHR::empty())
        .surface(surface.vk)
        .min_image_count(desc.image_count)
        .image_format(desc.format.into())
        .image_color_space(desc.color_space.into())
        .image_extent(slice_to_extent(desc.extent))
        .image_array_layers(1)
        .image_usage(desc.image_usage.into())
        .queue_family_indices(desc.family_indices.as_slice())
        .pre_transform(caps.current_transform)
        .composite_alpha(pick_composite_alpha(caps.supported_composite_alpha))
        .present_mode(desc.present_mode.into())
        .clipped(true);

    // Important for recreation
    if let Some(old) = old_swapchain {
        swapchain_info = swapchain_info.old_swapchain(old);
    }

    // SAFETY: `swapchain_info` and everything it points to outlive the call. Any
    // `old_swapchain` is retired by this call.
    let swapchain = unsafe { swapchain_loader.create_swapchain(&swapchain_info, None) }
        .map_err(ScreenPresenterCreateError::ErrorCreatingScreenPresenter)?;

    Ok(swapchain)
}

