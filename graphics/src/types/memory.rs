use ash::vk;
use vk_mem::{AllocationCreateInfo, AllocationCreateFlags};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryUsage {
    GpuOnly,
    CpuOnly,
    CpuToGpu,
    GpuToCpu,
}

impl MemoryUsage {
    pub fn allocation_info(self) -> AllocationCreateInfo {

        match self {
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
        }
    }
}

