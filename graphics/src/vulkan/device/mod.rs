use std::{ffi::CString, sync::Arc};
use ash::vk;

use bitflags::bitflags;
use crate::{util::logging::gfx_info, vulkan::surface::Surface};

use super::features::Features;
use super::instance::Instance;

mod selection;
mod logical;

pub struct DeviceCreateInfo {
    pub api_version: u32,
    pub features: Features,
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

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct QueueCapabilities: u32 {
        const NONE              = 0;
        const GRAPHICS          = 1 << 0;
        const PRESENT           = 1 << 1;
        const COMPUTE           = 1 << 2;
        const TRANSFER          = 1 << 3;
        const SPARSE_BINDING    = 1 << 4;
    }
}

#[derive(Debug, Clone)]
pub(crate) struct QueueFamilyInfo {
    pub index: u32,
    pub queue_count: u32,
    pub usage_count: u32,
    pub queue_capability: QueueCapabilities,
}

#[derive(Debug, Clone)]
pub(crate) struct QueueFamilyInfos {
    pub graphics: Option<QueueFamilyInfo>,
    pub transfer: Option<QueueFamilyInfo>,
    pub compute: Option<QueueFamilyInfo>,
    pub present: Option<QueueFamilyInfo>,
}

#[derive(Debug, Clone)]
pub(crate) struct DeviceCandidate {
    pub device: vk::PhysicalDevice,
    pub device_name: CString,
    pub device_type: vk::PhysicalDeviceType,
    pub queue_families: QueueFamilyInfos,

    pub vram_bytes: u64,
    pub api_version: u32,
    pub max_image2d: u32,
}

#[derive(Debug, Clone)]
pub struct Queue {
    pub(crate) queue: vk::Queue,
    pub(crate) family_info: QueueFamilyInfo,
}

#[derive(Debug, Clone)]
pub struct Queues {
    pub graphics: Option<Queue>,
    pub transfer: Option<Queue>,
    pub compute: Option<Queue>,
    pub present: Option<Queue>,
}

pub struct Device {
    pub(crate) physical: vk::PhysicalDevice,
    pub(crate) vk: ash::Device,
    pub queues: Queues,
    _instance: Arc<Instance>,    // Prevent child from outliving parent
}

impl Device {
    pub fn new(instance: Arc<Instance>, surface: Option<Arc<Surface>>, cfg: &DeviceCreateInfo) -> Result<Self, DeviceCreateError> {
        let physical_device = {
            let physical_devices = selection::get_physical_devices(&instance)?;
            selection::select_physical_device(&physical_devices, &instance, surface.as_deref())?
        };

        gfx_info!("GPU: {}", physical_device.device_name.to_string_lossy());

        let (logical_device, queues) = logical::build_logical_device(&instance, &physical_device, cfg.features, cfg)?;

        Ok(Self {
            physical: physical_device.device,
            vk: logical_device,
            queues,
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

