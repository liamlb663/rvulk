use ash::vk;

use crate::prelude::*;
use crate::core::device::Device;
use crate::core::sync::fence::Fence;

use super::buffer::CommandBuffer;

#[derive(Debug, thiserror::Error)]
pub enum SubmitError {
    #[error("Queue submit failed: {0}")]
    Submit(vk::Result),
}

pub struct SubmitInfo<'a> {
    pub wait_semaphores: &'a [WaitSemaphore<'a>],
    pub command_buffers: &'a [&'a CommandBuffer<'a>],
    pub signal_semaphores: &'a [SignalSemaphore<'a>],
}

impl Queue {
    pub fn submit(
        &self,
        device: &Device,
        submits: &[SubmitInfo],
        fence: Option<&Fence>,
    ) -> Result<(), SubmitError> {
        let mut all_wait: Vec<Vec<vk::SemaphoreSubmitInfo>> = Vec::new();
        let mut all_cmd: Vec<Vec<vk::CommandBufferSubmitInfo>> = Vec::new();
        let mut all_signal: Vec<Vec<vk::SemaphoreSubmitInfo>> = Vec::new();

        for info in submits {
            let wait: Vec<vk::SemaphoreSubmitInfo> = info.wait_semaphores.iter().map(|w| {
                match w {
                    WaitSemaphore::Binary(s, stage) => vk::SemaphoreSubmitInfo::default()
                        .semaphore(s.vk)
                        .stage_mask((*stage).into()),
                    WaitSemaphore::Timeline(s, value, stage) => vk::SemaphoreSubmitInfo::default()
                        .semaphore(s.vk)
                        .value(*value)
                        .stage_mask((*stage).into()),
                }
            }).collect();

            let cmd: Vec<vk::CommandBufferSubmitInfo> = info.command_buffers.iter().map(|cb| {
                vk::CommandBufferSubmitInfo::default()
                    .command_buffer(cb.vk)
            }).collect();

            let signal: Vec<vk::SemaphoreSubmitInfo> = info.signal_semaphores.iter().map(|s| {
                match s {
                    SignalSemaphore::Binary(s, stage) => vk::SemaphoreSubmitInfo::default()
                        .semaphore(s.vk)
                        .stage_mask((*stage).into()),
                    SignalSemaphore::Timeline(s, value, stage) => vk::SemaphoreSubmitInfo::default()
                        .semaphore(s.vk)
                        .value(*value)
                        .stage_mask((*stage).into()),
                }
            }).collect();

            all_wait.push(wait);
            all_cmd.push(cmd);
            all_signal.push(signal);
        }

        let vk_submits: Vec<vk::SubmitInfo2> = (0..submits.len()).map(|i| {
            vk::SubmitInfo2::default()
                .wait_semaphore_infos(&all_wait[i])
                .command_buffer_infos(&all_cmd[i])
                .signal_semaphore_infos(&all_signal[i])
        }).collect();

        let fence = fence.map_or(vk::Fence::null(), |fence| fence.vk);

        // SAFETY: `vk_submits` and the command buffers and semaphores it points to outlive the
        // call. `self.vk` is a queue of `device`.
        unsafe {
            device.vk.queue_submit2(self.vk, &vk_submits, fence)
                .map_err(SubmitError::Submit)
        }
    }
}

