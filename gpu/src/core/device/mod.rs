use std::{ffi::CString, sync::Arc};
use ash::vk;
use bitflags::bitflags;

use crate::{prelude::DeviceProperties, util::logging::gfx_info};

use self::surface::Surface;
use self::features::Features;
use self::instance::Instance;

pub mod instance;
pub mod surface;
pub mod features;
pub mod allocator;
pub mod debug_utils;

mod selection;
mod logical;
mod properties;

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
    pub(crate) vk: vk::Queue,
    pub(crate) family_info: QueueFamilyInfo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QueueType {
    Graphics,
    Transfer,
    Compute,
    Present,
}

#[derive(Debug, Clone)]
pub struct Queues {
    pub graphics: Queue,
    pub transfer: Option<Queue>,
    pub compute: Option<Queue>,
    pub present: Option<Queue>,
}

impl Queues {
    #[must_use]
    pub fn get_queue(&self, queue_type: QueueType) -> &Queue {
        match queue_type {
            QueueType::Graphics => None,
            QueueType::Transfer => self.transfer.as_ref(),
            QueueType::Compute => self.compute.as_ref(),
            QueueType::Present => self.present.as_ref(),
        }
        .unwrap_or(&self.graphics)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QueueAllocationPolicy {
    SingleQueue,
    AllowSibling,
    PreferDistinct,
}

pub struct DeviceCreateInfo {
    pub api_version: u32,
    pub features: Features,
    pub requested_extensions: Vec<CString>,
    pub queue_policy: QueueAllocationPolicy,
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

pub(crate) struct DeviceExtensions {
    pub shader_object: Option<ash::ext::shader_object::Device>,
    pub extended_dynamic_state3: Option<ash::ext::extended_dynamic_state3::Device>,
    pub vertex_input_dynamic_state: Option<ash::ext::vertex_input_dynamic_state::Device>,
}

pub struct Device {
    pub(crate) physical: vk::PhysicalDevice,
    pub(crate) vk: ash::Device,
    pub queues: Queues,
    pub resource_queue_indices: Vec<u32>,
    pub(crate) ext: DeviceExtensions,
    pub properties: DeviceProperties,
    pub(crate) vk_properties: vk::PhysicalDeviceProperties,
    _instance: Arc<Instance>,
}

impl Device {
    pub fn new(instance: Arc<Instance>, surface: Option<&Surface>, cfg: &DeviceCreateInfo) -> Result<Self, DeviceCreateError> {
        let physical_device = {
            let physical_devices = selection::get_physical_devices(&instance)?;
            selection::select_physical_device(&physical_devices, &instance, surface, cfg.queue_policy, cfg.features)?
        };

        gfx_info!("GPU: {}", physical_device.device_name.to_string_lossy());

        let (logical_device, queues) = logical::build_logical_device(&instance, &physical_device, cfg.features, cfg)?;

        let resource_queue_indices: Vec<u32> = {
            let mut seen = std::collections::HashSet::new();
            [Some(&queues.graphics), queues.transfer.as_ref(), queues.compute.as_ref()]
                .into_iter()
                .flatten()
                .filter_map(|q| seen.insert(q.family_info.index).then_some(q.family_info.index))
                .collect()
        };

        let has_shader_object = cfg.features.with_mandatory().contains(features::Features::SHADER_OBJECT);
        let ext = DeviceExtensions {
            shader_object: has_shader_object
                .then(|| ash::ext::shader_object::Device::new(&instance.vk, &logical_device)),
            extended_dynamic_state3: has_shader_object
                .then(|| ash::ext::extended_dynamic_state3::Device::new(&instance.vk, &logical_device)),
            vertex_input_dynamic_state: has_shader_object
                .then(|| ash::ext::vertex_input_dynamic_state::Device::new(&instance.vk, &logical_device)),
        };

        let (properties, vk_properties) = properties::query(
            &instance, physical_device.device, surface, cfg.features.with_mandatory(),
        );

        Ok(Self {
            physical: physical_device.device,
            vk: logical_device,
            queues,
            resource_queue_indices,
            ext,
            properties,
            vk_properties,
            _instance: instance
        })
    }

    pub fn wait_idle(&self) {
        // SAFETY: `self.vk` is a live device. Waiting for idle has no other preconditions.
        unsafe { self.vk.device_wait_idle().ok(); }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: every object created from this device holds an `Arc<Device>`, so all of them
        // are gone by now.
        unsafe {
            self.vk.destroy_device(None);
        }
    }
}

