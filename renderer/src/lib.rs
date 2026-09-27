mod frame_sync;
mod frame_data;
mod render_object;
mod render_queue;

pub use frame_data::{FrameData, FrameDataCreateError, FrameDataWriteError};
pub use frame_sync::{FrameSync, FrameSyncCreateError};
pub use render_object::{PushConstantData, RenderObject};
pub use render_queue::RenderQueue;

use std::sync::Arc;

use gpu::{
    context::Context,
    core::{
        commands::{
            buffer::CommandError,
            pool::CommandPoolError,
            submit::{SubmitInfo, SubmitError},
        },
        sync::{
            fence::FenceError,
            semaphore::SemaphoreError,
        },
    },
    frame_graph::FrameGraph,
    prelude::*,
    presenters::screen_presenter::{ScreenPresenter, ScreenPresenterCreateError, ScreenPresenterRecreateInfo},
    window::Window,
};

#[cfg(feature = "imgui")]
use gpu::imgui::Imgui;

#[derive(Debug, thiserror::Error)]
pub enum RendererCreateError {
    #[error("Failed to initialize frame sync: {0}")]
    FrameSync(#[from] FrameSyncCreateError),
}

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("Fence error: {0}")]
    Fence(#[from] FenceError),
    #[error("Command pool error: {0}")]
    CommandPool(#[from] CommandPoolError),
    #[error("Command error: {0}")]
    Command(#[from] CommandError),
    #[error("Submit error: {0}")]
    Submit(#[from] SubmitError),
    #[error("Present error: {0}")]
    Present(PresentError),
    #[error("Swapchain recreate error: {0}")]
    Recreate(#[from] ScreenPresenterCreateError),
    #[error("Semaphore error: {0}")]
    Semaphore(#[from] SemaphoreError),
    #[error("Failed to recreate frame sync: {0}")]
    FrameSyncRecreate(FrameSyncCreateError),
    #[cfg(feature = "imgui")]
    #[error("ImGui render error: {0}")]
    Imgui(String),
}

#[must_use]
pub enum FrameOutcome {
    Presented,
    Skipped,
    Recreated { new_extent: [u32; 2] },
}

pub struct Renderer {
    ctx: Arc<Context>,
    presenter: ScreenPresenter,
    frame_sync: FrameSync,
    frame_index: usize,
}

impl Renderer {
    pub fn new(
        ctx: Arc<Context>,
        presenter: ScreenPresenter,
    ) -> Result<Self, RendererCreateError> {
        let frame_sync = FrameSync::new(&ctx)?;
        Ok(Self { ctx, presenter, frame_sync, frame_index: 0 })
    }

    #[inline] #[must_use]
    pub fn frame_index(&self) -> usize { self.frame_index }

    #[cfg(feature = "imgui")]
    pub fn render_with_imgui(
        &mut self,
        window: &Window,
        imgui: &mut Imgui,
        frame_graph: &mut FrameGraph,
    ) -> Result<FrameOutcome, RenderError> {
        if self.presenter.needs_recreate() {
            let fb = window.get_framebuffer_size();
            self.ctx.device.wait_idle();
            self.frame_sync.reset_semaphores(&self.ctx)?;
            // SAFETY: `wait_idle` above guarantees the GPU is no longer using the old
            // swapchain.
            unsafe {
                let _ = self.presenter.recreate(&ScreenPresenterRecreateInfo {
                    extent: Some(fb),
                    ..Default::default()
                });
            };
            imgui.discard_frame();
            return Ok(FrameOutcome::Recreated { new_extent: fb });
        }

        if self.presenter.is_suspended() {
            imgui.discard_frame();
            return Ok(FrameOutcome::Skipped);
        }

        let acquired = match self.presenter.acquire_image(
            u64::MAX,
            &AcquireSync::Binary(&self.frame_sync.image_available),
        ) {
            Ok(img) => img,
            Err(PresentError::OutOfDate | PresentError::SurfaceLost) => {
                imgui.discard_frame();
                return Ok(FrameOutcome::Skipped);
            }
            Err(e) => return Err(RenderError::Present(e)),
        };

        record_and_submit_imgui(
            &self.ctx,
            &mut self.frame_sync,
            frame_graph,
            &acquired,
            imgui,
        )?;

        let _ = self.presenter.present(acquired, &self.frame_sync.render_finished);
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(FrameOutcome::Presented)
    }

    pub fn render(&mut self, window: &Window, frame_graph: &mut FrameGraph) -> Result<FrameOutcome, RenderError> {
        if self.presenter.needs_recreate() {
            let fb = window.get_framebuffer_size();

            self.ctx.device.wait_idle();
            self.frame_sync.reset_semaphores(&self.ctx)?;

            // SAFETY: `wait_idle` above guarantees the GPU is no longer using the old
            // swapchain.
            unsafe {
                self.presenter.recreate(&ScreenPresenterRecreateInfo {
                    extent: Some(fb),
                    ..Default::default()
                })?;
            };

            self.frame_sync = FrameSync::new(&self.ctx)
                .map_err(RenderError::FrameSyncRecreate)?;

            return Ok(FrameOutcome::Recreated { new_extent: fb });
        }

        if self.presenter.is_suspended() {
            return Ok(FrameOutcome::Skipped);
        }

        let acquired = match self.presenter.acquire_image(
            u64::MAX,
            &AcquireSync::Binary(&self.frame_sync.image_available),
        ) {
            Ok(img) => img,
            Err(PresentError::OutOfDate | PresentError::SurfaceLost) => {
                return Ok(FrameOutcome::Skipped);
            }
            Err(e) => return Err(RenderError::Present(e)),
        };

        record_and_submit(
            &self.ctx,
            &mut self.frame_sync,
            frame_graph,
            &acquired,
        )?;

        let _ = self.presenter.present(acquired, &self.frame_sync.render_finished);

        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(FrameOutcome::Presented)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let () = self.ctx.device.wait_idle();
    }
}

#[cfg(feature = "imgui")]
fn record_and_submit_imgui(
    ctx: &Context,
    frame_sync: &mut FrameSync,
    frame_graph: &mut FrameGraph,
    acquired: &AcquiredImage,
    imgui: &mut Imgui,
) -> Result<(), RenderError> {
    frame_sync.in_flight.wait(u64::MAX)?;
    frame_sync.in_flight.reset()?;
    frame_sync.cmd_pool.reset()?;

    let mut cbs = frame_sync.cmd_pool.buffers_mut();
    let mut rec = cbs.get(0).begin(ctx)?;

    frame_graph.execute(&mut rec, acquired)?;
    imgui.render(&mut rec, acquired.image, acquired.view, acquired.extent)
        .map_err(|e| RenderError::Imgui(e.to_string()))?;

    let cb_done = rec.end()?;

    ctx.device.queues
        .get_queue(QueueType::Graphics)
        .submit(
            &ctx.device,
            &[SubmitInfo {
                wait_semaphores:   &[WaitSemaphore::Binary(
                    &frame_sync.image_available,
                    PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                )],
                command_buffers:   &[&cb_done],
                signal_semaphores: &[SignalSemaphore::Binary(
                    &frame_sync.render_finished,
                    PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                )],
            }],
            Some(&frame_sync.in_flight),
        )?;

    Ok(())
}

fn record_and_submit(
    ctx: &Context,
    frame_sync: &mut FrameSync,
    frame_graph: &mut FrameGraph,
    acquired: &AcquiredImage,
) -> Result<(), RenderError> {
    frame_sync.in_flight.wait(u64::MAX)?;
    frame_sync.in_flight.reset()?;
    frame_sync.cmd_pool.reset()?;

    let mut cbs = frame_sync.cmd_pool.buffers_mut();
    let mut rec = cbs.get(0).begin(ctx)?;
    frame_graph.execute(&mut rec, acquired)?;
    let cb_done = rec.end()?;

    ctx.device.queues
        .get_queue(QueueType::Graphics)
        .submit(
            &ctx.device,
            &[SubmitInfo {
                wait_semaphores:   &[WaitSemaphore::Binary(
                    &frame_sync.image_available,
                    PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                )],
                command_buffers:   &[&cb_done],
                signal_semaphores: &[SignalSemaphore::Binary(
                    &frame_sync.render_finished,
                    PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                )],
            }],
            Some(&frame_sync.in_flight),
        )?;

    Ok(())
}

