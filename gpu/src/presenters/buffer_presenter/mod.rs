use std::sync::Arc;

use crate::resource_store::ResourceStore;
use crate::prelude::*;
use crate::util::logging::gfx_warn;
use crate::core::resources::buffer::{Buffer, BufferCreateError};
use crate::core::commands::buffer::CommandError;
use crate::core::commands::pool::{CommandPool, CommandPoolCreateInfo, CommandPoolError};
use crate::core::commands::submit::SubmitInfo;
use crate::core::sync::fence::{Fence, FenceError};
use crate::core::resources::image::{Image, ImageCreateError};
use crate::core::resources::image_view::{ImageView, ImageViewCreateInfo, ImageViewError};
use crate::core::sync::semaphore::BinarySemaphore;
use crate::context::Context;

mod binary_cpu_semaphore;

#[derive(Debug, thiserror::Error)]
pub enum BufferPresenterCreateError {
    #[error("Error creating the render images: {0}")]
    ImageCreate(ImageCreateError),
    #[error("Error creating the render image views: {0}")]
    ImageViewCreate(ImageViewError),
    #[error("Error creating the readback buffers: {0}")]
    BufferCreate(BufferCreateError),
    #[error("Error creating the render image fences: {0}")]
    FenceCreateError(FenceError),
    #[error("Error creating the command pools: {0}")]
    CommandPoolError(CommandPoolError),
    #[error("Error creating the commands: {0}")]
    CommandError(CommandError),
}

pub struct BufferPresenterCreateInfo {
    pub extent: [u32; 2],
    pub color_mode: PresenterColorMode,
    pub image_usage: ImageUsage,
    pub image_count: u32,
}

pub struct PresentedFrame {
    pub frame_number: u32,
    pub extent: [u32; 2],
    pub data: Vec<u8>, // RGBA bytes (BGRA→RGBA converted)
}

struct FrameResources {
    image: ImageHandle,
    image_view: ImageViewHandle,
    buffer: BufferHandle,
    pool: CommandPool,
    copy_finished: Fence,
    image_available: binary_cpu_semaphore::BinarySemaphore,
}

impl FrameResources {
    fn new(
        context: &Context,
        cfg: &BufferPresenterCreateInfo,
        index: u32,
    ) -> Result<Self, BufferPresenterCreateError> {
        if cfg.color_mode != PresenterColorMode::Sdr8 {
            gfx_warn!("Color Mode not Sdr8!");
        }

        let img_desc = ImageDescription {
            name: Some(format!("Buffer Presenter Image: {index}")),
            image_type: ImageType::new(ImageDimension::D2, 1),
            extent: [cfg.extent[0], cfg.extent[1], 1],
            mip_levels: 1,
            samples: SampleCount::X1,
            format: cfg.color_mode.preferred_surface_format().0,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: cfg.image_usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
        };

        let image = Image::new(context, &img_desc)
            .map_err(BufferPresenterCreateError::ImageCreate)?;

        let view_cfg = ImageViewCreateInfo {
            name_override: Some(format!("Buffer Presenter View: {index}")),
            image_type_override: None,
            base_mip: 0,
            mip_count: None,
            base_layer: 0,
            layer_count: None,
        };

        let image_view = ImageView::new(image, context, &view_cfg)
            .map_err(BufferPresenterCreateError::ImageViewCreate)?;

        let buf_desc = BufferDescription {
            name: Some(format!("Buffer Presenter Readback Buffer: {index}")),
            size: u64::from(cfg.extent[0] * cfg.extent[1] * 4),
            minimum_alignment: None,
            buffer_usage: BufferUsage::COPY_DST,
            memory_usage: MemoryUsage::GpuToCpu,
            memory_flags: MemoryFlags::NONE,
        };

        let buffer = Buffer::new(context, &buf_desc)
            .map_err(BufferPresenterCreateError::BufferCreate)?;

        let copy_name = format!("Buffer Presenter Copy Fence: {index}");
        let copy_finished = Fence::new(context)
            .map_err(BufferPresenterCreateError::FenceCreateError)?
            .with_name(copy_name);
        copy_finished.reset().map_err(BufferPresenterCreateError::FenceCreateError)?;

        let image_available = binary_cpu_semaphore::BinarySemaphore::new(true);

        let pool_cfg = CommandPoolCreateInfo {
            queue: context.device.queues.get_queue(QueueType::Transfer),
            transient: false,
        };

        let mut pool = CommandPool::new(context, pool_cfg)
            .map_err(BufferPresenterCreateError::CommandPoolError)?;
        pool.allocate_primary_buffers(1)
            .map_err(BufferPresenterCreateError::CommandPoolError)?;

        let mut buffers = pool.buffers_mut();
        let cmd_buffer = buffers.get(0);
        let mut recording = cmd_buffer
            .begin(context)
            .map_err(BufferPresenterCreateError::CommandError)?;

        recording
            .copy_image_to_buffer(&image, ImageLayout::CopySrc, &buffer, &[
                BufferImageCopy {
                    buffer_offset: 0,
                    buffer_row_length: 0,
                    buffer_image_height: 0,
                    aspect: Aspect::Color,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                    image_offset: [0, 0, 0],
                    image_extent: [cfg.extent[0], cfg.extent[1], 1],
                },
            ])
            .map_err(BufferPresenterCreateError::CommandError)?;

        recording
            .end()
            .map_err(BufferPresenterCreateError::CommandError)?;

        Ok(Self { image, image_view, buffer, pool, copy_finished, image_available })
    }

    fn destroy(self, resources: &ResourceStore) {
        let _ = resources.image_views.destroy(self.image_view, 0);
        let _ = resources.images.destroy(self.image, 0);
        let _ = resources.buffers.destroy(self.buffer, 0);

        drop(self.pool);
        drop(self.copy_finished);
        drop(self.image_available);
    }
}

fn bgra_to_rgba_in_place(pixels: &mut [u8]) {
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
}

pub struct BufferPresenter {
    frame_resources: Vec<FrameResources>,
    frame_number: u32,
    next_index: u32,
    image_count: u32,
    context: Arc<Context>,
    extent: [u32; 2],
    pending_frame: Option<PresentedFrame>,
}

impl BufferPresenter {
    pub fn new(
        context: Arc<Context>,
        cfg: &BufferPresenterCreateInfo,
    ) -> Result<Self, BufferPresenterCreateError> {
        debug_assert_eq!(cfg.color_mode, PresenterColorMode::Sdr8);

        let mut frames = Vec::with_capacity(cfg.image_count as usize);
        for i in 0..cfg.image_count {
            frames.push(FrameResources::new(&context, cfg, i)?);
        }

        Ok(Self {
            frame_resources: frames,
            frame_number: 0,
            next_index: 0,
            image_count: cfg.image_count,
            context,
            extent: cfg.extent,
            pending_frame: None,
        })
    }

    /// Takes the most recently presented frame off the presenter.
    /// Returns `None` if `present()` has not been called since the last `take_frame()`.
    pub fn take_frame(&mut self) -> Option<PresentedFrame> {
        self.pending_frame.take()
    }

    #[must_use]
    pub fn extent(&self) -> [u32; 2] {
        self.extent
    }
}

impl Presenter for BufferPresenter {
    fn acquire_image(
        &mut self,
        _timeout: u64,
        acquire: &AcquireSync,
    ) -> Result<AcquiredImage, PresentError> {
        let index = self.next_index;
        let frame = &self.frame_resources[index as usize];
        self.next_index = (index + 1) % self.image_count;

        frame.image_available.wait();

        let output = AcquiredImage {
            index,
            image: frame.image,
            view: frame.image_view,
            extent: self.extent,
            sync: self.image_sync(),
        };

        match acquire {
            AcquireSync::Timeline { sem, value } => {
                sem.signal(*value)
                    .map_err(|_| PresentError::AcquireSyncSignalError)?;
            }
            AcquireSync::Fence(fence) => {
                self.context
                    .device
                    .queues
                    .get_queue(QueueType::Transfer)
                    .submit(&self.context.device, &[], Some(fence))
                    .map_err(PresentError::SubmitError)?;
            }
            AcquireSync::Binary(sema) => {
                let submit = SubmitInfo {
                    wait_semaphores: &[],
                    command_buffers: &[],
                    signal_semaphores: &[SignalSemaphore::Binary(sema, PipelineStages::NONE)],
                };

                self.context
                    .device
                    .queues
                    .get_queue(QueueType::Transfer)
                    .submit(&self.context.device, &[submit], None)
                    .map_err(PresentError::SubmitError)?;
            }
        }

        Ok(output)
    }

    fn present(
        &mut self,
        img: AcquiredImage,
        render_finished: &BinarySemaphore,
    ) -> Result<(), PresentError> {
        let frame_number = self.frame_number;
        let extent = self.extent;

        let data = {
            let frame = &mut self.frame_resources[img.index as usize];

            let mut buffers = frame.pool.buffers_mut();
            let cmd_buf = buffers.get(0);

            let submit_info = SubmitInfo {
                wait_semaphores: &[WaitSemaphore::Binary(
                    render_finished,
                    PipelineStages::TRANSFER,
                )],
                command_buffers: &[&cmd_buf],
                signal_semaphores: &[],
            };

            self.context
                .device
                .queues
                .get_queue(QueueType::Transfer)
                .submit(&self.context.device, &[submit_info], Some(&frame.copy_finished))
                .map_err(PresentError::SubmitError)?;

            frame
                .copy_finished
                .wait(u64::MAX)
                .map_err(|e| {
                    if e == FenceError::Timeout {
                        PresentError::Timeout
                    } else {
                        PresentError::FenceError(e)
                    }
                })?;
            frame.copy_finished.reset().map_err(PresentError::FenceError)?;

            let mut bytes = self
                .context
                .resources
                .buffers
                .with(&frame.buffer, |buf| -> Result<Vec<u8>, PresentError> {
                    let size = buf.buffer_description.size;
                    let len = usize::try_from(size).map_err(|_| {
                        PresentError::BufferMapError(MapError::InvalidDataSize(0, size))
                    })?;
                    let mut bytes = vec![0u8; len];
                    let mut mem = buf.memory_guard();
                    mem.read_bytes(0, &mut bytes).map_err(PresentError::BufferMapError)?;
                    Ok(bytes)
                })
                .map_err(|_| PresentError::SurfaceLost)??;

            let expected = (extent[0] as usize) * (extent[1] as usize) * 4;
            let rgba = &mut bytes[..expected];
            bgra_to_rgba_in_place(rgba);

            let data = rgba.to_vec();
            frame.image_available.signal();
            data
        };

        self.pending_frame = Some(PresentedFrame { frame_number, extent, data });
        self.frame_number += 1;

        Ok(())
    }

    fn image_sync(&self) -> AcquiredImageSync {
        AcquiredImageSync {
            desired_layout: ImageLayout::CopySrc,
            desired_syncpoint: SyncPoint::TRANSFER_READ,
            acquire_syncpoint: SyncPoint::NONE,
        }
    }
}

impl Drop for BufferPresenter {
    fn drop(&mut self) {
        for frame in self.frame_resources.drain(..) {
            frame.destroy(&self.context.resources);
        }
    }
}

