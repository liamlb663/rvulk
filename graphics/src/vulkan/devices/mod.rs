use std::ffi::CString;
use ash::vk;

use super::instance::Instance;

pub struct DeviceCreateInfo {
    pub app_name: String,
    pub app_version: u32,
    pub api_version: u32,
    pub validation: bool,

    pub requested_layers: Vec<CString>,
    pub requested_extensions: Vec<CString>,
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceCreateError {
    #[error("Failed to enumerate physical devices: {0}")]
    EnumeratePhysical(vk::Result),
    #[error("No Vulkan-capable GPUs were found")]
    NoPhysicalDevices,
    #[error("No suitable physical device satisfied the requirements")]
    NoSuitableDevice,
    #[error("Missing required device extension on {device}: {ext:?}")]
    MissingExtension { device: String, ext: CString },
    #[error("Required queue family (flags {0:?}) not found on selected device")]
    QueueFamilyNotFound(vk::QueueFlags),
    #[error("Failed to create logical device: {0}")]
    CreateDevice(vk::Result),
}

pub struct Device {
}

impl Device {
    pub fn new(instance: &Instance, _cfg: &DeviceCreateInfo) -> Result<Self, DeviceCreateError> {
        let physical_devices = unsafe { 
            instance.instance
                .enumerate_physical_devices()
                .map_err(DeviceCreateError::EnumeratePhysical)?
        };

        if physical_devices.is_empty() {
            return Err(DeviceCreateError::NoPhysicalDevices);
        }

        Ok(Self {})
    }
}

impl Drop for Device {
    fn drop(&mut self) {
    }
}

