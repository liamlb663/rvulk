use std::sync::Arc;

use ash::{
    khr::surface::Instance as VkSurface,
    vk
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{vulkan::instance::Instance, window::Window};

#[derive(Debug, thiserror::Error)]
pub enum SurfaceCreateError {
    #[error("Failed to create surface: {0}")]
    CreateError(vk::Result),
    #[error("Failed to get window handles: {0}")]
    WindowHandleError(raw_window_handle::HandleError),
}

pub struct Surface {
    pub(crate) loader: VkSurface,
    pub(crate) vk: vk::SurfaceKHR,
    _instance: Arc<Instance>,    // Prevent child from outliving parent
}

impl Surface {
    pub fn new(instance: Arc<Instance>, window: &Window) -> Result<Self, SurfaceCreateError> {
        let loader = VkSurface::new(&instance.entry, &instance.vk);

        let vk = unsafe {
            let pwindow = &window.pwindow;
            let display_handle = pwindow.display_handle().map_err(|e| SurfaceCreateError::WindowHandleError(e))?;
            let window_handle = pwindow.window_handle().map_err(|e| SurfaceCreateError::WindowHandleError(e))?;

            ash_window::create_surface(&instance.entry, &instance.vk, display_handle.as_raw(), window_handle.as_raw(), None)
        }.map_err(SurfaceCreateError::CreateError)?;

        Ok(Self {
            loader: loader,
            vk: vk,
            _instance: instance
        })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            self.loader.destroy_surface(self.vk, None);
        }
    }
}

