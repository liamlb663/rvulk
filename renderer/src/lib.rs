pub mod frame_graph;
mod frame_sync;
mod frame_data;
mod render_object;
mod render_queue;

pub use frame_data::{FrameData, FrameDataCreateError, FrameDataWriteError};
pub use frame_sync::{FrameSync, FrameSyncCreateError};
pub use render_object::{PushConstantData, RenderObject};
pub use render_queue::RenderQueue;

use std::sync::Arc;

use frame_graph::{FrameGraph, PassError};

use gpu::{
    context::Context,
    core::{
        commands::{
            buffer::CommandError,
            pool::CommandPoolError,
            recording::Recording,
            submit::{SubmitInfo, SubmitError},
        },
        sync::{
            fence::FenceError,
            semaphore::SemaphoreError,
        },
    },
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
    #[error("Frame graph pass error: {0}")]
    Pass(#[from] PassError),
    #[error("Submit error: {0}")]
    Submit(#[from] SubmitError),
    #[error("Present error: {0}")]
    Present(PresentError),
    #[error("Swapchain recreate error: {0}")]
    Recreate(#[from] ScreenPresenterCreateError),
    #[error("Semaphore error: {0}")]
    Semaphore(#[from] SemaphoreError),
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
        frames_in_flight: u32,
    ) -> Result<Self, RendererCreateError> {
        let frame_sync = FrameSync::new(&ctx, frames_in_flight, presenter.desc.image_count)?;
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
        let mut recorded = false;
        let outcome = self.frame(window, |rec, acquired| {
            recorded = true;
            frame_graph.execute(rec, acquired)?;
            imgui.render(rec, acquired.image, acquired.view, acquired.extent)
                .map_err(|e| RenderError::Imgui(e.to_string()))
        })?;
        if !recorded {
            imgui.discard_frame();
        }
        Ok(outcome)
    }

    pub fn render(&mut self, window: &Window, frame_graph: &mut FrameGraph) -> Result<FrameOutcome, RenderError> {
        self.frame(window, |rec, acquired| Ok(frame_graph.execute(rec, acquired)?))
    }

    fn frame(
        &mut self,
        window: &Window,
        record: impl FnOnce(&mut Recording<'_>, &AcquiredImage) -> Result<(), RenderError>,
    ) -> Result<FrameOutcome, RenderError> {
        if self.presenter.needs_recreate() {
            let fb = window.get_framebuffer_size();

            self.ctx.device.wait_idle();
            if let Some(last) = self.frame_sync.last_submission() {
                self.ctx.resources.free_ready(last);
            }

            // SAFETY: `wait_idle` above guarantees the GPU is no longer using the old
            // swapchain.
            unsafe {
                self.presenter.recreate(&ScreenPresenterRecreateInfo {
                    extent: Some(fb),
                    ..Default::default()
                })?;
            };
            self.frame_sync.reset_semaphores(&self.ctx, self.presenter.desc.image_count)?;

            return Ok(FrameOutcome::Recreated { new_extent: fb });
        }

        if self.presenter.is_suspended() {
            return Ok(FrameOutcome::Skipped);
        }

        let slot_count = self.frame_sync.slots.len();
        let slot = &mut self.frame_sync.slots[self.frame_index % slot_count];
        slot.in_flight.wait(u64::MAX)?;

        let acquired = match self.presenter.acquire_image(
            u64::MAX,
            &AcquireSync::Binary(&slot.image_available),
        ) {
            Ok(img) => img,
            Err(PresentError::OutOfDate | PresentError::SurfaceLost) => {
                return Ok(FrameOutcome::Skipped);
            }
            Err(e) => return Err(RenderError::Present(e)),
        };

        slot.cmd_pool.reset()?;
        let mut cbs = slot.cmd_pool.buffers_mut();
        let mut rec = cbs.get(0).begin(&self.ctx)?;
        record(&mut rec, &acquired)?;
        let cb_done = rec.end()?;

        let render_finished = &self.frame_sync.render_finished[acquired.index as usize];

        slot.in_flight.reset()?;
        slot.submission = Some(self.ctx.resources.begin_submission());
        self.ctx.device.queues
            .get_queue(QueueType::Graphics)
            .submit(
                &self.ctx.device,
                &[SubmitInfo {
                    wait_semaphores:   &[WaitSemaphore::Binary(
                        &slot.image_available,
                        PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                    )],
                    command_buffers:   &[&cb_done],
                    signal_semaphores: &[SignalSemaphore::Binary(
                        render_finished,
                        PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                    )],
                }],
                Some(&slot.in_flight),
            )?;

        let _ = self.presenter.present(acquired, render_finished);
        self.frame_index = self.frame_index.wrapping_add(1);

        let next = &self.frame_sync.slots[self.frame_index % slot_count];
        next.in_flight.wait(u64::MAX)?;
        if let Some(completed) = next.submission {
            self.ctx.resources.free_ready(completed);
        }

        Ok(FrameOutcome::Presented)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let () = self.ctx.device.wait_idle();
    }
}

