mod frame_sync;
mod frame_data;
mod render_object;
mod render_queue;

pub use frame_data::FrameData;
pub use frame_sync::FrameSync;
pub use render_object::{DrawCall, Material, PushConstantData, RenderObject};
pub use render_queue::RenderQueue;

pub const FRAMES_IN_FLIGHT: usize = 2;

use std::sync::Arc;

use graphics::{
    context::Context,
    core::commands::submit::SubmitInfo,
    frame_graph::FrameGraph,
    prelude::*,
    presenters::screen_presenter::{ScreenPresenter, ScreenPresenterRecreateInfo},
    window::Window,
};

#[cfg(feature = "imgui")]
use graphics::imgui::Imgui;

#[must_use]
pub enum FrameOutcome {
    Presented,
    Skipped,
}

pub struct Renderer {
    ctx:         Arc<Context>,
    presenter:   ScreenPresenter,
    frame_sync:  FrameSync,
    frame_graph: FrameGraph,
    frame_index: usize,
}

impl Renderer {
    pub fn new(
        ctx:         Arc<Context>,
        presenter:   ScreenPresenter,
        frame_graph: FrameGraph,
    ) -> anyhow::Result<Self> {
        let frame_sync = FrameSync::new(Arc::clone(&ctx))?;
        Ok(Self { ctx, presenter, frame_sync, frame_graph, frame_index: 0 })
    }

    #[inline]
    pub fn frame_index(&self) -> usize { self.frame_index }

    #[cfg(feature = "imgui")]
    pub fn render_with_imgui(
        &mut self,
        window: &Window,
        imgui:  &mut Imgui,
    ) -> anyhow::Result<FrameOutcome> {
        if self.presenter.needs_recreate() {
            let fb = window.get_framebuffer_size();
            self.ctx.device.wait_idle();
            self.frame_sync.reset_semaphores(&self.ctx)?;
            unsafe {
                let _ = self.presenter.recreate(&ScreenPresenterRecreateInfo {
                    extent: Some(fb),
                    ..Default::default()
                });
            };
            imgui.discard_frame();
            return Ok(FrameOutcome::Skipped);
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
            Err(PresentError::OutOfDate) | Err(PresentError::SurfaceLost) => {
                imgui.discard_frame();
                return Ok(FrameOutcome::Skipped)
            }
            Err(e) => return Err(e.into()),
        };

        record_and_submit_imgui(
            &self.ctx,
            &mut self.frame_sync,
            &mut self.frame_graph,
            &acquired,
            imgui,
        )?;

        let _ = self.presenter.present(acquired, &self.frame_sync.render_finished);
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(FrameOutcome::Presented)
    }

    pub fn render(&mut self, window: &Window) -> anyhow::Result<FrameOutcome> {
        if self.presenter.needs_recreate() {
            let fb = window.get_framebuffer_size();

            self.ctx.device.wait_idle();
            self.frame_sync.reset_semaphores(&self.ctx)?;

            unsafe {
                self.presenter.recreate(&ScreenPresenterRecreateInfo {
                    extent: Some(fb),
                    ..Default::default()
                }).map_err(|e| anyhow::anyhow!("{e}"))?;
            };

            self.frame_sync = FrameSync::new(Arc::clone(&self.ctx))?;

            return Ok(FrameOutcome::Skipped);
        }

        if self.presenter.is_suspended() {
            return Ok(FrameOutcome::Skipped);
        }

        let acquired = match self.presenter.acquire_image(
            u64::MAX,
            &AcquireSync::Binary(&self.frame_sync.image_available),
        ) {
            Ok(img) => img,
            Err(PresentError::OutOfDate) | Err(PresentError::SurfaceLost) => {
                return Ok(FrameOutcome::Skipped)
            }
            Err(e) => return Err(e.into()),
        };

        record_and_submit(
            &self.ctx,
            &mut self.frame_sync,
            &mut self.frame_graph,
            &acquired,
        )?;

        let _ = self.presenter.present(acquired, &self.frame_sync.render_finished);

        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(FrameOutcome::Presented)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let _ = self.ctx.device.wait_idle();
    }
}

#[cfg(feature = "imgui")]
fn record_and_submit_imgui(
    ctx:        &Context,
    frame_sync: &mut FrameSync,
    frame_graph: &mut FrameGraph,
    acquired:   &AcquiredImage,
    imgui:      &mut Imgui,
) -> anyhow::Result<()> {
    frame_sync.in_flight.wait(u64::MAX)?;
    frame_sync.in_flight.reset()?;
    frame_sync.cmd_pool.reset()?;

    let mut cbs = frame_sync.cmd_pool.buffers_mut();
    let mut rec = cbs.get(0).begin(ctx)?;

    frame_graph.execute(&mut rec, acquired)?;
    imgui.render(&mut rec, acquired.image, acquired.view, acquired.extent)?;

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
    ctx:         &Context,
    frame_sync:  &mut FrameSync,
    frame_graph: &mut FrameGraph,
    acquired:    &AcquiredImage,
) -> anyhow::Result<()> {
    frame_sync.in_flight.wait(u64::MAX)?;
    frame_sync.in_flight.reset()?;
    frame_sync.cmd_pool.reset()?;

    let mut cbs  = frame_sync.cmd_pool.buffers_mut();
    let mut rec  = cbs.get(0).begin(ctx)?;
    frame_graph.execute(&mut rec, acquired)?;
    let cb_done  = rec.end()?;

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
