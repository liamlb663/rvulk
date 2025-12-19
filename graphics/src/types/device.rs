use std::ffi::CString;

use ash::vk;
use bitflags::bitflags;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QueueAllocationPolicy {
    SingleQueue,
    AllowSibling,
    PreferDistinct,
}

