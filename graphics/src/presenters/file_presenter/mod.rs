use std::path::PathBuf;
use std::sync::Arc;

use image::{ImageBuffer, Rgba};

use crate::resource_store::ResourceStore;
use crate::types::*;
use crate::util::logging::gfx_warn;
use crate::vulkan::buffer::{Buffer, BufferCreateError};
use crate::vulkan::commands::buffer::CommandError;
use crate::vulkan::commands::pool::{CommandPool, CommandPoolCreateInfo, CommandPoolError};
use crate::vulkan::commands::submit::SubmitInfo;
use crate::vulkan::fence::{Fence, FenceError};
use crate::vulkan::image::ImageCreateError;
use crate::vulkan::image_view::{ImageView, ImageViewCreateInfo, ImageViewError};
use crate::vulkan::semaphore::BinarySemaphore;
use crate::{context::Context, vulkan::image::Image};

mod binary_cpu_semaphore;

#[derive(Debug, thiserror::Error)]
pub enum FilePresenterCreateError {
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

pub struct FilePresenterCreateInfo {
    pub extent: [u32; 2],
    pub color_mode: PresenterColorMode,
    pub image_usage: ImageUsage,
    pub image_count: u32,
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
        cfg: &FilePresenterCreateInfo,
        index: u32,
    ) -> Result<Self, FilePresenterCreateError> {
        if cfg.color_mode != PresenterColorMode::Sdr8 { gfx_warn!("Color Mode not Sdr8!"); }

        let img_desc = ImageDescription {
            name: Some(format!("File Presenter Image: {index}")),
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

        let image = Image::new(context, &img_desc).map_err(FilePresenterCreateError::ImageCreate)?;

        let view_cfg = ImageViewCreateInfo {
            name_override: Some(format!("File Presenter View: {index}")),
            image_type_override: None,
            base_mip: 0,
            mip_count: None,
            base_layer: 0,
            layer_count: None,
        };

        let image_view = ImageView::new(image.clone(), context, &view_cfg).map_err(FilePresenterCreateError::ImageViewCreate)?;

        let buf_desc = BufferDescription {
            name: Some(format!("File Presenter Readback Buffer: {index}")),
            size: (cfg.extent[0] * cfg.extent[1] * 4) as u64,    // TODO: Add other format support
            minimum_alignment: None,
            buffer_usage: BufferUsage::COPY_DST,
            memory_usage: MemoryUsage::GpuToCpu,
            memory_flags: MemoryFlags::NONE
        };

        let buffer = Buffer::new(context, &buf_desc).map_err(FilePresenterCreateError::BufferCreate)?;

        let copy_name = format!("File Presenter Copy Fence: {index}");
        let copy_finished = Fence::new(context)
            .map_err(FilePresenterCreateError::FenceCreateError)?
            .with_name(copy_name);
        copy_finished.reset().unwrap(); // TODO: Rid fo the unwarp

        let image_available = binary_cpu_semaphore::BinarySemaphore::new(true);

        let pool_cfg = CommandPoolCreateInfo {
            queue: context.device.queues.get_queue(QueueType::Transfer),
            transient: false
        };

        let mut pool = CommandPool::new(context, pool_cfg).map_err(FilePresenterCreateError::CommandPoolError)?;
        pool.allocate_primary_buffers(1).map_err(FilePresenterCreateError::CommandPoolError)?;

        let mut buffers = pool.buffers_mut();
        let cmd_buffer = buffers.get(0);
        let mut recording = cmd_buffer.begin().map_err(FilePresenterCreateError::CommandError)?;

        recording.copy_image_to_buffer(context, &image, ImageLayout::CopySrc, &buffer, &[
            BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                aspect: Aspect::Color,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
                image_offset: [0,0,0],
                image_extent: [cfg.extent[0], cfg.extent[1], 1],
            }
        ]).map_err(FilePresenterCreateError::CommandError)?;

        recording.end().map_err(FilePresenterCreateError::CommandError)?;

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

#[derive(Debug, Clone)]
pub struct OutputConfig {
    pub dir: PathBuf,
    pub prefix: String,
    pub ext: String,
    pub zero_pad: usize,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            dir: PathBuf::from("./output"),
            prefix: "frame_".to_string(),
            ext: "png".to_string(),
            zero_pad: 4,
        }
    }
}

pub struct FilePresenter {
    frame_resources: Vec<FrameResources>,
    frame_number: u32,
    next_index: u32,
    context: Arc<Context>,
    extent: [u32; 2],
    output: OutputConfig
}

impl FilePresenter {
    pub fn new(context: Arc<Context>, cfg: &FilePresenterCreateInfo) -> Result<Self, FilePresenterCreateError> {
        debug_assert_eq!(cfg.color_mode, PresenterColorMode::Sdr8);

        let mut frames = Vec::with_capacity(cfg.image_count as usize);
        for i in 0..cfg.image_count {
            frames.push(FrameResources::new(&context, cfg, i)?);
        }

        Ok(Self {
            frame_resources: frames,
            frame_number: 0,
            next_index: 0,
            context,
            extent: cfg.extent,
            output: OutputConfig::default(),
        })
    }

        pub fn set_output_dir<P: AsRef<std::path::Path>>(&mut self, dir: P) -> std::io::Result<()> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        self.output.dir = dir;
        Ok(())
    }

    pub fn set_output_naming<S1: Into<String>, S2: Into<String>>(
        &mut self,
        prefix: S1,
        zero_pad: usize,
        ext: S2,
    ) {
        self.output.prefix = prefix.into();
        self.output.zero_pad = zero_pad;
        self.output.ext = ext.into();
    }

    fn output_path(&self, frame_number: u32) -> std::path::PathBuf {
        let name = format!(
            "{}{:0width$}.{}",
            self.output.prefix,
            frame_number,

            self.output.ext,
            width = self.output.zero_pad
        );
        self.output.dir.join(name)

    }
}

fn bgra_to_rgba_in_place(pixels: &mut [u8]) {
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

}

impl Presenter for FilePresenter {
    fn acquire_image<'a> (
        &mut self,
        _timeout: u64,
        acquire: &AcquireSync
    ) -> Result<AcquiredImage, PresentError> {
        // Get and return the frame
        let index = self.next_index;
        let frame = &self.frame_resources[index as usize];
        self.next_index += 1;
        self.next_index %= self.frame_resources.len() as u32;

        frame.image_available.wait();

        let output = AcquiredImage {
            index,
            image: frame.image,
            view: frame.image_view,
        };

        // First Signal the Acquire Sync
        match acquire {
            AcquireSync::Timeline { sem, value } => {
                sem.signal(*value)
                .map_err(|_| PresentError::AcquireSyncSignalError)?
            },
            AcquireSync::Fence(fence) => {
                self.context.device.queues.get_queue(QueueType::Transfer)
                    .submit(&self.context.device, &[], Some(&fence))
                    .map_err(PresentError::SubmitError)?;
            },
            AcquireSync::Binary(sema) => {
                let submit = SubmitInfo {
                    wait_semaphores: &[],
                    command_buffers: &[],
                    signal_semaphores: &[SignalSemaphore::Binary(sema, PipelineStages::NONE)],
                };

                self.context.device.queues.get_queue(QueueType::Transfer)
                    .submit(&self.context.device, &[submit], None)
                    .map_err(PresentError::SubmitError)?;
            },
        };

        Ok(output)
    }

    fn present(&mut self, img: AcquiredImage, render_finished: &BinarySemaphore) -> Result<(), PresentError> {
        let path = self.output_path(self.frame_number);
        let frame = &mut self.frame_resources[img.index as usize];

        let mut buffers = frame.pool.buffers_mut();
        let buffer = buffers.get(0);

        let submit_info = SubmitInfo {
            wait_semaphores: &[WaitSemaphore::Binary(render_finished, PipelineStages::TRANSFER)],
            command_buffers: &[&buffer],
            signal_semaphores: &[]
        };

        self.context.device.queues.get_queue(QueueType::Transfer)
            .submit(&self.context.device, &[submit_info], Some(&frame.copy_finished))
            .map_err(PresentError::SubmitError)?;

        frame.copy_finished.wait(u64::max_value()).map_err(|e| {
            if e == FenceError::Timeout {
                PresentError::Timeout
            } else {
                PresentError::FenceError(e)
            }
        })?;
        frame.copy_finished.reset().map_err(PresentError::FenceError)?;

        let mut bytes = self.context.resources.buffers.with(&frame.buffer, |buf| -> Result<Vec<u8>, PresentError> {
            let mut bytes = vec![0u8; buf.buffer_description.size as usize];

            let mut mem = buf.memory_guard();

            mem.read_bytes(0, &mut bytes).map_err(PresentError::BufferMapError)?;

            Ok(bytes)
        }).map_err(|_| PresentError::SurfaceLost)??;

        let expected = (self.extent[0] as usize) * (self.extent[1] as usize) * 4;
        let rgba = &mut bytes[..expected]; // in case buffer is larger than needed
        bgra_to_rgba_in_place(rgba);

        let img_buf: ImageBuffer<Rgba<u8>, _> =
            ImageBuffer::from_raw(self.extent[0], self.extent[1], rgba.to_vec())
                .ok_or(PresentError::IoError)?;

        img_buf
            .save(&path)
            .map_err(|_| PresentError::IoError)?;

        self.frame_number += 1;

        frame.image_available.signal();

        Ok(())
    }

    fn desired_layout(&self) -> ImageLayout {
        ImageLayout::CopySrc
    }
}

impl Drop for FilePresenter {
    fn drop(&mut self) {
        for frame in self.frame_resources.drain(..) {
            frame.destroy(&self.context.resources);

        }
    }
}

