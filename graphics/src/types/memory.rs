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
        const NONE      = 0;
        const MAPPED    = 1 << 0;
    }
}

impl MemoryFlags {
    pub(crate) fn apply_to_info(self, info: &mut AllocationCreateInfo) {
        if self.contains(MemoryFlags::MAPPED) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SharingMode {
    Exclusive,
    Concurrent(RequiredQueues),
}

