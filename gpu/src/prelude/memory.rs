use std::ptr::NonNull;

use ash::vk;
use bitflags::bitflags;
use vk_mem::{AllocationCreateInfo, AllocationCreateFlags};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryUsage {
    GpuOnly,
    CpuOnly,
    CpuToGpu,
    GpuToCpu,
}

impl MemoryUsage {
    pub(crate) fn allocation_info(self, flags: MemoryFlags) -> AllocationCreateInfo {
        let mut info = match self {
            // Device local, no CPU access
            MemoryUsage::GpuOnly => AllocationCreateInfo {
                flags: AllocationCreateFlags::empty(),
                required_flags: vk::MemoryPropertyFlags::DEVICE_LOCAL,
                preferred_flags: vk::MemoryPropertyFlags::empty(),
                ..Default::default()
            },

            // CPU visible, cached (readback, staging)
            MemoryUsage::CpuOnly => AllocationCreateInfo {
                flags: AllocationCreateFlags::HOST_ACCESS_SEQUENTIAL_WRITE,
                required_flags: vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::HOST_COHERENT,
                preferred_flags: vk::MemoryPropertyFlags::HOST_CACHED,
                ..Default::default()
            },

            // Upload buffers
            MemoryUsage::CpuToGpu => AllocationCreateInfo {
                flags: AllocationCreateFlags::HOST_ACCESS_SEQUENTIAL_WRITE,
                required_flags: vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::HOST_COHERENT,
                preferred_flags: vk::MemoryPropertyFlags::DEVICE_LOCAL,
                ..Default::default()
            },

            // Readback buffers
            MemoryUsage::GpuToCpu => AllocationCreateInfo {
                flags: AllocationCreateFlags::HOST_ACCESS_RANDOM,
                required_flags: vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::HOST_CACHED,
                preferred_flags: vk::MemoryPropertyFlags::empty(),
                ..Default::default()
            },
        };

        flags.apply_to_info(&mut info);
        info
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MemoryFlags: u32 {
        const NONE          = 0;
        const ALWAYS_MAPPED = 1 << 0;
    }
}

impl MemoryFlags {
    pub(crate) fn apply_to_info(self, info: &mut AllocationCreateInfo) {
        if self.contains(MemoryFlags::ALWAYS_MAPPED) {
            info.flags |= AllocationCreateFlags::MAPPED;
        }
    }
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct RequiredQueues: u32 {
        const NONE              = 0;
        const GRAPHICS          = 1 << 0;
        const TRANSFER          = 1 << 1;
        const COMPUTE           = 1 << 2;
        const PRESENT           = 1 << 3;
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MapError {
    #[error("Data is not mappable (HOST_VISIBLE not set)")]
    NotMappable,
    #[error("Data is already mapped")]
    AlreadyMapped,
    #[error("Data isn't mapped")]
    NotMapped,
    #[error("Data is persistently mapped and can't be unmapped")]
    PersistentlyMapped,
    #[error("Data isn't owned by the engine (swapchain image)")]
    NotOwned,
    #[error("Allocator returned a null mapping")]
    NullMapping,
    #[error("Allocator failed to map memory: {0}")]
    AllocationError(#[from] vk::Result),
    #[error("Incorrect Size and/or Offset given: ({0},{1})")]
    InvalidDataSize(u64,u64),
    #[error("Mapped pointer is not properly aligned for typed access: required alignment {0}")]
    InvalidAlignment(usize),
    #[error("Zero-sized types are not supported for typed mapped access")]
    ZeroSizedType,
    #[error("Buffer size {0} is not a multiple of element size {1}")]
    InvalidElementCount(usize, usize),
}

#[derive(Clone, Copy, Debug)]
pub struct MemoryInfo {
    pub size: u64,
    pub offset: u64,
    pub is_mapped: bool,
    pub is_mappable: bool,
    pub is_coherent: bool,
    pub(crate) mapped_ptr: Option<NonNull<u8>>,
}

