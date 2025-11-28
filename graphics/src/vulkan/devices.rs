use std::{ffi::CString, sync::Arc};
use ash::vk;
use logical::Queues;

use crate::{util::logging::gfx_info, vulkan::{devices::logical::build_logical_device, surface::Surface}};

use super::instance::Instance;

mod selection;
mod logical;

pub struct DeviceCreateInfo {
    pub api_version: u32,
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

pub struct QueueFamily {
    pub index: u32,
    pub queue_count: u32,
    pub queue_flags: vk::QueueFamilyProperties,
}

pub struct Device {
    pub(crate) _physical: vk::PhysicalDevice,
    pub(crate) vk: ash::Device,
    pub(crate) _queues: Queues,
    _instance: Arc<Instance>,    // Prevent child from outliving parent
}

impl Device {
    pub fn new(instance: Arc<Instance>, surface: Option<Arc<Surface>>, cfg: &DeviceCreateInfo) -> Result<Self, DeviceCreateError> {
        let physical_device = {
            let physical_devices = selection::get_physical_devices(&instance)?;
            selection::select_physical_device(&physical_devices, &instance, surface.as_deref())?
        };

        gfx_info!("GPU: {}", physical_device.device_name.to_string_lossy());

        let (logical_device, queues) = build_logical_device(&instance, &physical_device, cfg)?;

        dbg!(&queues);

        Ok(Self {
            _physical: physical_device.device,
            vk: logical_device,
            _queues: queues,
            _instance: instance
        })
    }

    pub fn wait_idle(&self) {
        unsafe { self.vk.device_wait_idle().ok(); }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            self.vk.destroy_device(None);
        }
    }
}

