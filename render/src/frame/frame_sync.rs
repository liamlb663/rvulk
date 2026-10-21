use std::sync::Arc;

use gpu::{
    context::Context,
    core::{
        commands::pool::{CommandPool, CommandPoolCreateInfo, CommandPoolError},
        sync::{
            fence::{Fence, FenceError},
            semaphore::{BinarySemaphore, SemaphoreError},
        },
    },
    prelude::*,
};

#[derive(Debug, thiserror::Error)]
pub enum FrameSyncCreateError {
    #[error("frames_in_flight must be at least 1")]
    NoFramesInFlight,
    #[error("Failed to create command pool: {0}")]
    CommandPool(#[from] CommandPoolError),
    #[error("Failed to create semaphore: {0}")]
    Semaphore(#[from] SemaphoreError),
    #[error("Failed to create fence: {0}")]
    Fence(#[from] FenceError),
}

/// What one frame in flight records and waits on.
pub struct FrameSlot {
    pub cmd_pool:        CommandPool,
    pub image_available: BinarySemaphore,
    pub in_flight:       Fence,
    /// The resource store's number for this slot's last submission.
    pub submission:      Option<u64>,
}

pub struct FrameSync {
    pub slots:           Vec<FrameSlot>,
    /// One per swapchain image: presentation may still wait on it after the frame's fence has
    /// signalled.
    pub render_finished: Vec<BinarySemaphore>,
}

impl FrameSync {
    pub fn new(
        ctx:              &Arc<Context>,
        frames_in_flight: u32,
        swapchain_images: u32,
    ) -> Result<Self, FrameSyncCreateError> {
        if frames_in_flight == 0 {
            return Err(FrameSyncCreateError::NoFramesInFlight);
        }

        let queue = ctx.device.queues.get_queue(QueueType::Graphics);

        let slots = (0..frames_in_flight)
            .map(|i| {
                let mut cmd_pool = CommandPool::new(ctx, CommandPoolCreateInfo {
                    queue,
                    transient: false,
                })?;
                cmd_pool.allocate_primary_buffers(1)?;

                Ok(FrameSlot {
                    cmd_pool,
                    image_available: BinarySemaphore::new(ctx, Some(&format!("image_available[{i}]")))?,
                    in_flight:       Fence::new(ctx)?.with_name(format!("in_flight[{i}]")),
                    submission:      None,
                })
            })
            .collect::<Result<Vec<_>, FrameSyncCreateError>>()?;

        Ok(Self { slots, render_finished: render_finished(ctx, swapchain_images)? })
    }

    /// Replaces the semaphores after a swapchain recreate. The GPU must be idle.
    pub fn reset_semaphores(&mut self, ctx: &Arc<Context>, swapchain_images: u32) -> Result<(), SemaphoreError> {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            slot.image_available = BinarySemaphore::new(ctx, Some(&format!("image_available[{i}]")))?;
        }
        self.render_finished = render_finished(ctx, swapchain_images)?;
        Ok(())
    }

    #[must_use]
    pub fn last_submission(&self) -> Option<u64> {
        self.slots.iter().filter_map(|s| s.submission).max()
    }
}

fn render_finished(ctx: &Arc<Context>, swapchain_images: u32) -> Result<Vec<BinarySemaphore>, SemaphoreError> {
    (0..swapchain_images)
        .map(|i| BinarySemaphore::new(ctx, Some(&format!("render_finished[{i}]"))))
        .collect()
}
