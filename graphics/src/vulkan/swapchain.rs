use std::sync::Arc;

use ash::vk;

use crate::{context::Context, types::{RequiredQueues, SharingMode}};

#[derive(Debug, thiserror::Error)]
pub enum SwapchainCreateError {
    #[error("Error creating swapchain: {0}")]
    ErrorCreatingSwapchain(vk::Result),
    #[error("No valid surface")]
    NoSurface,
    #[error("Error querying surface properties")]
    SurfaceQuery(vk::Result),
}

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

pub struct SwapchainCreateInfo {
    pub sharing_mode: SwapchainSharingMode,
    pub color_mode: SwapchainColorMode,
}

pub struct Swapchain {
    pub(crate) vk: vk::SwapchainKHR,
    _sharing_mode: SharingMode,
}

impl Swapchain {
    pub fn new(context: Arc<Context>, cfg: SwapchainCreateInfo) -> Result<Self, SwapchainCreateError> {
        let swapchain_loader = ash::khr::swapchain::Device::new(
            &context.instance.vk,
            &context.device.vk
        );

        let surface = context.surface.as_ref().ok_or(SwapchainCreateError::NoSurface)?;

        let caps = unsafe {
            surface.loader.get_physical_device_surface_capabilities(
                context.device.physical,
                surface.vk,
            )
        }.map_err(SwapchainCreateError::SurfaceQuery)?;

        let (sharing_mode, family_indices) = swapchain_sharing(&context, cfg.sharing_mode);
        let (image_format, image_color_space) = cfg.color_mode.preferred_surface_format();

        let swapchain_info = vk::SwapchainCreateInfoKHR::default()
            .image_format(image_format)
            .image_color_space(image_color_space)
            .image_sharing_mode(sharing_mode.into())
            .queue_family_indices(family_indices.as_slice())
            .image_array_layers(1)
            .pre_transform(caps.current_transform)
            .composite_alpha(pick_composite_alpha(caps.supported_composite_alpha))
            .image_extent(caps.current_extent)
            .surface(surface.vk);

        let swapchain = unsafe {
            swapchain_loader.create_swapchain(&swapchain_info, None)
        }.map_err(SwapchainCreateError::ErrorCreatingSwapchain)?;

        Ok(Self{
            vk: swapchain,
            _sharing_mode: sharing_mode.into(),
        })
    }
}
