use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::context::Context;
use crate::prelude::*;
use crate::core::sync::semaphore::BinarySemaphore;

use super::buffer_presenter::{BufferPresenter, BufferPresenterCreateError, BufferPresenterCreateInfo};

pub type GoldenImageTesterCreateInfo = BufferPresenterCreateInfo;

#[derive(Debug)]
pub enum FrameCompareResult {
    Pass,
    Fail,
    Error(String),
}

pub struct GoldenImageTester {
    inner: BufferPresenter,
    reference_dir: PathBuf,
    prefix: String,
    zero_pad: usize,
    results: Vec<(u32, FrameCompareResult)>,
}

impl GoldenImageTester {
    pub fn new(
        context: Arc<Context>,
        cfg: &GoldenImageTesterCreateInfo,
    ) -> Result<Self, BufferPresenterCreateError> {
        let inner = BufferPresenter::new(context, cfg)?;

        Ok(Self {
            inner,
            reference_dir: PathBuf::from("./reference"),
            prefix: "frame_".to_string(),
            zero_pad: 4,
            results: Vec::new(),
        })
    }

    pub fn set_reference_dir<P: AsRef<Path>>(&mut self, dir: P) {
        self.reference_dir = dir.as_ref().to_path_buf();
    }

    pub fn results(&self) -> &[(u32, FrameCompareResult)] {
        &self.results
    }

    pub fn all_passed(&self) -> bool {
        self.results.iter().all(|(_, r)| matches!(r, FrameCompareResult::Pass))
    }

    fn reference_path(&self, frame_number: u32) -> PathBuf {
        let name = format!(
            "{}{:0width$}.png",
            self.prefix,
            frame_number,
            width = self.zero_pad
        );
        self.reference_dir.join(name)
    }
}

impl Presenter for GoldenImageTester {
    fn acquire_image<'a>(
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
        let path = self.reference_path(frame.frame_number);

        let result = match image::open(&path) {
            Err(e) => FrameCompareResult::Error(format!(
                "Could not load reference '{}': {e}",
                path.display()
            )),
            Ok(ref_img) => {
                let ref_rgba = ref_img.to_rgba8();
                let (w, h) = ref_rgba.dimensions();

                if w != frame.extent[0] || h != frame.extent[1] {
                    FrameCompareResult::Error(format!(
                        "Dimension mismatch: reference {}x{}, frame {}x{}",
                        w, h, frame.extent[0], frame.extent[1],
                    ))
                } else if ref_rgba.as_raw() == &frame.data {
                    FrameCompareResult::Pass
                } else {
                    FrameCompareResult::Fail
                }
            }
        };

        self.results.push((frame.frame_number, result));

        Ok(())
    }

    fn desired_layout(&self) -> ImageLayout {
        self.inner.desired_layout()
    }
}
