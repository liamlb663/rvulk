use std::sync::Arc;

use ash::vk;

use super::device::{Device, Queue};
use crate::context::Context;

pub struct CommandPoolCreateInfo<'a> {
    pub queue: &'a Queue,
}

#[derive(Debug, thiserror::Error)]
pub enum CommandPoolError {
    #[error("Failed to create command pool: {0}")]
    CreatePool(vk::Result),
    #[error("Failed to allocate command buffers: {0}")]
    AllocateBuffers(vk::Result),
}

pub struct CommandPool {
    pub(crate) vk: vk::CommandPool,
    device: Arc<Device>,    // Prevent child from outliving parent
}

impl CommandPool {
    pub fn new(context: &Context, cfg: CommandPoolCreateInfo) -> Result<Self, CommandPoolError> {
        let create_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(cfg.queue.family_info.index);

        let device = context.device.clone();

        let command_pool = unsafe {
            device.vk.create_command_pool(&create_info, None).map_err(CommandPoolError::CreatePool)?
        };

        Ok(Self {
            vk: command_pool,
            device
        })
    }

    pub fn allocate_command_buffers(&self, count: u32) -> Result<Vec<vk::CommandBuffer>, CommandPoolError> {
        let alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.vk)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(count);

        unsafe {
            self.device.vk.allocate_command_buffers(&alloc_info)
                .map_err(CommandPoolError::AllocateBuffers)
        }
    }

    pub fn reset(&self) {
        unsafe {
            self.device
                .vk
                .reset_command_pool(self.vk, vk::CommandPoolResetFlags::empty())
                .unwrap();
        }
    }
}

impl Drop for CommandPool {
    fn drop(&mut self) {
        unsafe {
            self.device.vk.destroy_command_pool(self.vk, None);
        }
    }
}

