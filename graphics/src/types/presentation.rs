use crate::types::*;
use crate::vulkan::semaphore::BinarySemaphore;

pub enum RecoveryHint {
    Retry,
    Recreate,
    Fatal,
}

pub trait PresenterErrorExt {
    fn hint(&self) -> RecoveryHint;
}

pub struct AcquiredImage {
    pub index: u32,
    pub image: ImageHandle,
    pub view: ImageViewHandle,
}

pub trait Presenter {
    type AcquireSync<'a>: Copy
    where
        Self: 'a;

    type Error: std::error::Error + Send + Sync + 'static + PresenterErrorExt;

    fn acquire_image(&mut self, timeout: u64, acquire: Self::AcquireSync<'_>) -> Result<AcquiredImage, Self::Error>;
    fn present(&mut self, img: AcquiredImage, render_finished: &BinarySemaphore) -> Result<(), Self::Error>;
}

