use std::sync::Arc;

use graphics::{
    context::Context,
    core::{
        commands::pool::{CommandPool, CommandPoolCreateInfo},
        sync::{
            fence::Fence,
            semaphore::BinarySemaphore,
        },
    },
    prelude::*,
};

pub struct FrameSync {
    pub cmd_pool:        CommandPool,
    pub image_available: BinarySemaphore,
    pub render_finished: BinarySemaphore,
    pub in_flight:       Fence,
}

impl FrameSync {
    pub fn new(ctx: Arc<Context>) -> anyhow::Result<Self> {
        let queue = ctx.device.queues.get_queue(QueueType::Graphics);

        let mut cmd_pool = CommandPool::new(&*ctx, CommandPoolCreateInfo {
            queue,
            transient: false,
        })?;
        cmd_pool.allocate_primary_buffers(1)?;

        let image_available = BinarySemaphore::new(
            Arc::clone(&ctx), Some("image_available"),
        )?;
        let render_finished = BinarySemaphore::new(
            Arc::clone(&ctx), Some("render_finished"),
        )?;

        let in_flight = Fence::new(&*ctx)?.with_name("in_flight");

        Ok(Self { cmd_pool, image_available, render_finished, in_flight })
    }

    pub fn reset_semaphores(&mut self, ctx: &Arc<Context>) -> anyhow::Result<()> {
        self.image_available = BinarySemaphore::new(Arc::clone(ctx), Some("image_available"))?;
        self.render_finished = BinarySemaphore::new(Arc::clone(ctx), Some("render_finished"))?;
        Ok(())
    }
}
