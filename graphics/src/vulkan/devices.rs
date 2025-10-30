use std::{ffi::CString, sync::Arc};
use ash::vk;

use crate::vulkan::surface::Surface;

use super::instance::Instance;

mod selection;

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

pub struct QueueFamily {
    pub index: u32,
    pub queue_count: u32,
    pub queue_flags: vk::QueueFamilyProperties,
}

pub struct Device {
    pub(crate) physical: vk::PhysicalDevice,
    pub(crate) vk: ash::Device,
    _instance: Arc<Instance>,    // Prevent child from outliving parent
}

impl Device {
    pub fn new(instance: Arc<Instance>, surface: Option<Arc<Surface>>, cfg: &DeviceCreateInfo) -> Result<Self, DeviceCreateError> {
        let physical_device = {
            let physical_devices = selection::get_physical_devices(&instance)?;
            selection::select_physical_device(&physical_devices, &instance, surface.as_deref())?
        };

        dbg!(&physical_device);

        let queue_priority = [1.0f32];
        let queue_info = vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&queue_priority);

        let enabled_extension_names: Vec<*const i8> = cfg.requested_extensions.iter().map(|s| s.as_ptr()).collect();

        let features = vk::PhysicalDeviceFeatures::default();

        let device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(std::slice::from_ref(&queue_info))
            .enabled_extension_names(&enabled_extension_names)
            .enabled_features(&features);

        let logical_device = unsafe {
            instance.vk
                .create_device(physical_device.device, &device_info, None)
                .map_err(DeviceCreateError::CreateDevice)?
        };

        Ok(Self {
            physical: physical_device.device,
            vk: logical_device,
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

