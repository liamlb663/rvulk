use std::sync::Arc;

use ash::vk;

use crate::context::Context;

#[derive(Debug, thiserror::Error)]
pub enum SwapchainCreateError {
    #[error("No error creating swapchain: {0}")]
    ErrorCreatingSwapchain(vk::Result),
    #[error("No valid surface")]
    NoSurface,
}

pub struct SwapchainCreateInfo {
}

pub struct Swapchain {
    pub(crate) vk: vk::SwapchainKHR,
}

impl Swapchain {
    pub fn new(context: Arc<Context>) -> Result<Self, SwapchainCreateError> {
        let swapchain_loader = ash::khr::swapchain::Device::new(
            &context.instance.vk,
            &context.device.vk
        );

        let surface = context.surface.as_ref().ok_or(SwapchainCreateError::NoSurface)?;

        let swapchain_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface.vk);

        let swapchain = unsafe {
            swapchain_loader.create_swapchain(&swapchain_info, None)
        }.map_err(SwapchainCreateError::ErrorCreatingSwapchain)?;

        Ok(Self{
            vk: swapchain
        })
    }
}
