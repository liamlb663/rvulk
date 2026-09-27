use std::{ptr::NonNull, sync::{Arc, Mutex, PoisonError}};

use ash::vk;
use vk_mem::Alloc;
use crate::{context::Context, prelude::*, util::logging::{gfx_trace, gfx_warn}, core::resources::buffer::memory::{BufferMemory, BufferMemoryGuard}};

mod memory;

#[derive(Debug, thiserror::Error)]
pub enum BufferDescriptionError {
    #[error("Buffer size must be non-zero: {0}")]
    ZeroSize(u64),
    #[error("Buffer usage must not be empty")]
    EmptyUsage,
    #[error("Invalid alignment: requested {0}, must be power-of-two")]
    InvalidAlignment(u64),
}

#[derive(Debug, thiserror::Error)]
pub enum BufferCreateError {
    #[error("Error with Buffer Description: {0}")]
    BufferDescriptionError(BufferDescriptionError),
    #[error("Error with Buffer Allocation: {0}")]
    AllocationError(vk::Result),
}

impl BufferDescription {
    pub fn validate(&self) -> Result<(), BufferDescriptionError> {
        if self.size == 0 {
            return Err(BufferDescriptionError::ZeroSize(self.size));
        }

        if self.buffer_usage.is_empty() {
            return Err(BufferDescriptionError::EmptyUsage);
        }

        if let Some(min) = self.minimum_alignment && (!min.is_power_of_two() || min == 0) {
            return Err(BufferDescriptionError::InvalidAlignment(min));
        }

        Ok(())
    }
}

pub struct Buffer {
    pub buffer_description: BufferDescription,
    pub(crate) vk: vk::Buffer,
    memory: Arc<Mutex<BufferMemory>>,
}

impl Buffer {
    pub fn new(context: &Context, cfg: &BufferDescription) -> Result<BufferHandle, BufferCreateError> {
        cfg.validate().map_err(BufferCreateError::BufferDescriptionError)?;

        let queue_indices = &context.device.resource_queue_indices;
        let sharing_mode = if queue_indices.len() > 1 {
            vk::SharingMode::CONCURRENT
        } else {
            vk::SharingMode::EXCLUSIVE
        };

        let buffer_info = vk::BufferCreateInfo::default()
            .size(cfg.size)
            .usage(cfg.buffer_usage.into())
            .sharing_mode(sharing_mode)
            .queue_family_indices(queue_indices);

        let create_info = cfg.memory_usage.allocation_info(cfg.memory_flags);

        // SAFETY: `buffer_info` and everything it points to outlive the call.
        let (buffer, allocation): (vk::Buffer, vk_mem::Allocation) = unsafe {
            context.allocator.vk.create_buffer(&buffer_info, &create_info)
                .map_err(BufferCreateError::AllocationError)?
        };

        let alloc_info = context.allocator.vk.get_allocation_info(&allocation);

        // SAFETY: `context.device.physical` was enumerated from `context.instance`, which is
        // alive.
        let mem_props = unsafe {
            context.instance.vk.get_physical_device_memory_properties(context.device.physical)
        };

        let property_flags = mem_props.memory_types[alloc_info.memory_type as usize].property_flags;
        let is_mappable = property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE);
        let is_coherent = property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);

        let mapped_ptr = NonNull::new(alloc_info.mapped_data.cast());
        let persistent = mapped_ptr.is_some();

        let memory_description = MemoryInfo {
            size:      alloc_info.size,
            offset:    alloc_info.offset,
            is_mapped: mapped_ptr.is_some(),
            mapped_ptr,
            is_mappable,
            is_coherent,
        };

        let memory = Arc::new(Mutex::new(BufferMemory {
            allocation,
            memory_description,
            persistent,
            allocator: Arc::clone(&context.allocator),
        }));

        let buffer = Self {
            vk: buffer,
            buffer_description: cfg.to_owned(),
            memory,
        };

        if let Some(name) = &cfg.name {
            context.debug_utils.name_buffer(&buffer, name.as_str());
        }

        Ok(context.resources.buffers.insert(buffer))
    }

    #[must_use]
    pub fn memory_guard(&self) -> BufferMemoryGuard<'_> {
        let lock = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        BufferMemoryGuard::from_lock(lock)
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let name = self.buffer_description.name.clone().unwrap_or("N/A".to_string());
        gfx_trace!("Dropped Buffer: {name}");

        let mut memory_guard = self.memory_guard();

        let memory = memory_guard.inner_mut();

        if memory.memory_description.is_mapped
            && !memory.persistent
            && let Err(e) = memory.unmap() {
            gfx_warn!("Failed to unmap buffer {name}: {e}");
        }

        // SAFETY: the buffer and allocation were created together by this allocator. The arena
        // only drops us once the GPU timeline has passed the last frame that used them.
        unsafe {
            memory.allocator.vk.destroy_buffer(self.vk, &mut memory.allocation);
        }
    }
}
