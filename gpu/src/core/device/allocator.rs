use std::sync::Arc;

use ash::vk;

use vk_mem::{Allocator as VmaAllocator, AllocatorCreateFlags, AllocatorCreateInfo};

use super::Device;
use super::features::Features;
use super::instance::Instance;

#[derive(Debug, thiserror::Error)]
pub enum AllocatorCreateError {
    #[error("Failed to create VMA allocator: {0}")]
    Vma(#[from] vk::Result),
}

pub struct Allocator {
    pub(crate) vk: VmaAllocator,
    _instance: Arc<Instance>,
    _device: Arc<Device>,
}

impl Allocator {
    pub fn new(instance: Arc<Instance>, device: Arc<Device>, features: Features) -> Result<Self, AllocatorCreateError> {
        let mut flags = AllocatorCreateFlags::empty();

        if features.contains(Features::BUFFER_DEVICE_ADDRESS) {
            flags |= AllocatorCreateFlags::BUFFER_DEVICE_ADDRESS;
        }
        if features.contains(Features::MAINTENANCE_4) {
            flags |= AllocatorCreateFlags::KHR_MAINTENANCE4;
        }

        let mut create_info = AllocatorCreateInfo::new(
            &instance.vk,
            &device.vk,
            device.physical,
        );
        create_info.flags = flags;

        // SAFETY: `create_info` borrows the live instance and device, and we store both Arcs so
        // they outlive the allocator.
        let vma = unsafe { VmaAllocator::new(create_info)? };
        Ok(Self {
            vk: vma,
            _instance: instance,
            _device: device
        })
    }
}
