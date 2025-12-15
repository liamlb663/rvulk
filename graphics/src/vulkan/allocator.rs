use std::sync::Arc;

use ash::vk;

use vk_mem::{Allocator as VmaAllocator, AllocatorCreateInfo};

use crate::vulkan::device::Device;
use crate::vulkan::instance::Instance;

pub struct AllocatorCreateInfoEx {
}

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
    pub fn new(instance: Arc<Instance>, device: Arc<Device>) -> Result<Self, AllocatorCreateError> {
        let create_info = AllocatorCreateInfo::new(
            &instance.vk,
            &device.vk,
            device.physical
        );

        // TODO: Flags should be added with `Features` Update

        let vma = unsafe { VmaAllocator::new(create_info)? };
        Ok(Self {
            vk: vma,
            _instance: instance,
            _device: device
        })
    }
}

