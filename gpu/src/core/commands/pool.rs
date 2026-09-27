use std::sync::Arc;

use ash::vk;

use crate::prelude::*;
use super::buffer::CommandBuffer;
use crate::context::Context;
use crate::core::device::Device;

#[derive(Clone, Copy)]
pub struct CommandPoolCreateInfo<'a> {
    pub queue: &'a Queue,
    pub transient: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum CommandPoolError {
    #[error("Failed to create command pool: {0}")]
    CreatePool(vk::Result),
    #[error("Failed to allocate command buffers: {0}")]
    AllocateBuffers(vk::Result),
    #[error("Failed to reset command pool: {0}")]
    ResetPool(vk::Result),
}

pub struct CommandBuffersMut<'a> {
    device: &'a Arc<Device>,
    bufs: &'a mut [vk::CommandBuffer],
}

impl<'a> CommandBuffersMut<'a> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.bufs.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bufs.is_empty()
    }

    pub fn get(&'a mut self, index: usize) -> CommandBuffer<'a> {
        let cb = self.bufs[index];
        CommandBuffer::new(self.device, cb)
    }

    pub fn iter_mut(&'a mut self) -> impl Iterator<Item = CommandBuffer<'a>> {
        self.bufs
            .iter()
            .copied()
            .map(|cb| CommandBuffer::new(self.device, cb))
    }

}

pub struct CommandPool {
    pub(crate) vk: vk::CommandPool,
    device: Arc<Device>,

    buffers: Vec<vk::CommandBuffer>,
    _queue_family_index: u32,
}

impl CommandPool {
    pub fn new(context: &Context, cfg: CommandPoolCreateInfo) -> Result<Self, CommandPoolError> {
        let mut create_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(cfg.queue.family_info.index);

        if cfg.transient { create_info = create_info.flags(vk::CommandPoolCreateFlags::TRANSIENT); }

        // SAFETY: `create_info` and everything it points to outlive the call.
        let command_pool = unsafe {
            context.device.vk.create_command_pool(&create_info, None)
                .map_err(CommandPoolError::CreatePool)?
        };

        Ok(Self {
            vk: command_pool,
            device: Arc::clone(&context.device),
            buffers: Vec::new(),
            _queue_family_index: cfg.queue.family_info.index,
        })
    }

    pub fn allocate_primary_buffers(&mut self, count: u32) -> Result<(), CommandPoolError> {
        if count == 0 {
            return Ok(());
        }

        let alloc = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.vk)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(count);

        // SAFETY: `alloc` refers to `self.vk`, and `&mut self` externally synchronises the
        // pool.
        let new_bufs = unsafe { self.device.vk.allocate_command_buffers(&alloc) }
            .map_err(CommandPoolError::AllocateBuffers)?;

        self.buffers.extend(new_bufs);
        Ok(())
    }

    pub fn reset(&mut self) -> Result<(), CommandPoolError> {
        // SAFETY: `&mut self` externally synchronises the pool. Callers only reset it once its
        // fence shows the GPU is done with its buffers.
        unsafe {
            self.device
                .vk
                .reset_command_pool(self.vk, vk::CommandPoolResetFlags::empty())
                .map_err(CommandPoolError::ResetPool)
        }
    }

    pub fn free_all_buffers(&mut self) {
        if !self.buffers.is_empty() {
            // SAFETY: every handle in `self.buffers` was allocated from `self.vk`, and they are
            // cleared right after so none is freed twice.
            unsafe {
                self.device.vk.free_command_buffers(self.vk, self.buffers.as_slice());
            }
            self.buffers.clear();
        }
    }

    pub fn buffers_mut(&mut self) -> CommandBuffersMut<'_> {
        CommandBuffersMut {
            device: &self.device,
            bufs: &mut self.buffers,
        }
    }
}

impl Drop for CommandPool {
    fn drop(&mut self) {
        self.free_all_buffers();
        // SAFETY: the buffers were freed above. The pool was created from `self.device`, which
        // we keep alive, and owners drop it only after its work has completed.
        unsafe {
            self.device.vk.destroy_command_pool(self.vk, None);
        }
    }
}
