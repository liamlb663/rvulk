use std::path::PathBuf;
use std::sync::Arc;

use image::{ImageBuffer, Rgba};

use crate::prelude::*;
use crate::core::sync::semaphore::BinarySemaphore;
use crate::context::Context;

use super::buffer_presenter::{BufferPresenter, BufferPresenterCreateInfo};
pub use super::buffer_presenter::BufferPresenterCreateError as FilePresenterCreateError;

pub struct FilePresenterCreateInfo {
    pub extent: [u32; 2],
    pub color_mode: PresenterColorMode,
    pub image_usage: ImageUsage,
    pub image_count: u32,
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
    inner: BufferPresenter,
    output: OutputConfig,
}

impl FilePresenter {
    pub fn new(
        context: Arc<Context>,
        cfg: &FilePresenterCreateInfo,
    ) -> Result<Self, FilePresenterCreateError> {
        let inner_cfg = BufferPresenterCreateInfo {
            extent: cfg.extent,
            color_mode: cfg.color_mode,
            image_usage: cfg.image_usage,
            image_count: cfg.image_count,
        };

        let inner = BufferPresenter::new(context, &inner_cfg)?;

        Ok(Self {
            inner,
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

    pub fn output_path(&self, frame_number: u32) -> std::path::PathBuf {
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

impl Presenter for FilePresenter {
    fn acquire_image(
        &mut self,
        timeout: u64,
        acquire: &AcquireSync,
    ) -> Result<AcquiredImage, PresentError> {
        self.inner.acquire_image(timeout, acquire)
    }

    fn present(
        &mut self,
        img: AcquiredImage,
        render_finished: &BinarySemaphore,
    ) -> Result<(), PresentError> {
        self.inner.present(img, render_finished)?;

        let frame = self.inner.take_frame().unwrap();
        let path = self.output_path(frame.frame_number);

        let img_buf: ImageBuffer<Rgba<u8>, _> =
            ImageBuffer::from_raw(frame.extent[0], frame.extent[1], frame.data)
                .ok_or(PresentError::IoError)?;

        img_buf.save(&path).map_err(|_| PresentError::IoError)?;

        Ok(())
    }

    fn desired_layout(&self) -> ImageLayout {
        self.inner.desired_layout()
    }

    fn desired_syncpoint(&self) -> SyncPoint {
        self.inner.desired_syncpoint()
    }
}
