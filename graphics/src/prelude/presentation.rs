use ash::vk;

use crate::prelude::*;
use crate::core::commands::submit::SubmitError;
use crate::core::sync::fence::{Fence, FenceError};
use crate::core::sync::semaphore::{BinarySemaphore, TimelineSemaphore};

pub enum RecoveryHint {
    Retry,
    Recreate,
    Fatal,
}

pub trait PresenterErrorExt {
    fn hint(&self) -> RecoveryHint;
}

#[derive(Clone, Copy)]
pub enum AcquireSync<'a> {
    Timeline { sem: &'a TimelineSemaphore, value: u64 },
    Fence(&'a Fence),
    Binary(&'a BinarySemaphore),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcquiredImageSync {
    pub desired_layout: ImageLayout,
    pub desired_syncpoint: SyncPoint,
    pub acquire_syncpoint: SyncPoint,
}

pub struct AcquiredImage {
    pub index: u32,
    pub image: ImageHandle,
    pub view: ImageViewHandle,
    pub extent: [u32; 2],
    pub sync: AcquiredImageSync,
}

#[derive(Debug, thiserror::Error)]
pub enum PresentError {
    #[error("Timeout while acquiring image")]
    Timeout,
    #[error("Submit Error")]
    SubmitError(SubmitError),
    #[error("Fence Error")]
    FenceError(FenceError),
    #[error("Incorrect acquire sync structure given")]
    InvalidAcquireSyncType,
    #[error("Failed to signal acquire sync")]
    AcquireSyncSignalError,
    #[error("Screen presenter out of date")]
    OutOfDate,
    #[error("Surface lost")]
    SurfaceLost,
    #[error("Device lost")]
    DeviceLost,
    #[error("vk error: {0}")]
    Unknown(vk::Result),
    #[error("Error mapping a buffer: {0}")]
    BufferMapError(MapError),
    #[error("Error outputting image to IO")]
    IoError,
}

impl PresenterErrorExt for PresentError {
    fn hint(&self) -> RecoveryHint {
        match self {
            PresentError::OutOfDate | PresentError::SurfaceLost => RecoveryHint::Recreate,
            PresentError::InvalidAcquireSyncType => RecoveryHint::Retry,

            PresentError::Timeout
                => RecoveryHint::Retry,

            PresentError::DeviceLost | PresentError::Unknown(_) => RecoveryHint::Fatal,
            PresentError::FenceError(_) |
            PresentError::BufferMapError(_) |
            PresentError::SubmitError(_) |
            PresentError::IoError |
            PresentError::AcquireSyncSignalError
                => RecoveryHint::Fatal,
        }
    }
}

pub trait Presenter {
    fn acquire_image(&mut self, timeout: u64, acquire: &AcquireSync) -> Result<AcquiredImage, PresentError>;
    fn present(&mut self, img: AcquiredImage, render_finished: &BinarySemaphore) -> Result<(), PresentError>;
    fn image_sync(&self) -> AcquiredImageSync;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorSpace {
    // The common / default
    SrgbNonLinear,

    // Wide gamut / HDR-related
    DisplayP3NonLinear,
    ExtendedSrgbLinear,
    ExtendedSrgbNonLinear,
    DisplayP3Linear,

    // BT standards (video / HDR)
    Bt709Linear,
    Bt709NonLinear,
    Bt2020Linear,
    Hdr10St2084,

    DolbyVision,
    Hlg,

    // Adobe RGB
    AdobeRgbLinear,
    AdobeRgbNonLinear,
}

impl From<ColorSpace> for vk::ColorSpaceKHR {
    fn from(cs: ColorSpace) -> Self {
        match cs {
            ColorSpace::SrgbNonLinear =>
                vk::ColorSpaceKHR::SRGB_NONLINEAR,

            ColorSpace::DisplayP3NonLinear =>
                vk::ColorSpaceKHR::DISPLAY_P3_NONLINEAR_EXT,
            ColorSpace::ExtendedSrgbLinear =>
                vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT,
            ColorSpace::ExtendedSrgbNonLinear =>
                vk::ColorSpaceKHR::EXTENDED_SRGB_NONLINEAR_EXT,
            ColorSpace::DisplayP3Linear =>
                vk::ColorSpaceKHR::DISPLAY_P3_LINEAR_EXT,

            ColorSpace::Bt709Linear =>
                vk::ColorSpaceKHR::BT709_LINEAR_EXT,
            ColorSpace::Bt709NonLinear =>
                vk::ColorSpaceKHR::BT709_NONLINEAR_EXT,
            ColorSpace::Bt2020Linear =>
                vk::ColorSpaceKHR::BT2020_LINEAR_EXT,

            ColorSpace::Hdr10St2084 =>
                vk::ColorSpaceKHR::HDR10_ST2084_EXT,
            ColorSpace::DolbyVision =>
                vk::ColorSpaceKHR::DOLBYVISION_EXT,
            ColorSpace::Hlg =>
                vk::ColorSpaceKHR::HDR10_HLG_EXT,

            ColorSpace::AdobeRgbLinear =>
                vk::ColorSpaceKHR::ADOBERGB_LINEAR_EXT,
            ColorSpace::AdobeRgbNonLinear =>
                vk::ColorSpaceKHR::ADOBERGB_NONLINEAR_EXT,
        }
    }
}

impl TryFrom<vk::ColorSpaceKHR> for ColorSpace {
    type Error = ();

    fn try_from(cs: vk::ColorSpaceKHR) -> Result<Self, Self::Error> {
        match cs {
            vk::ColorSpaceKHR::SRGB_NONLINEAR =>
                Ok(ColorSpace::SrgbNonLinear),

            vk::ColorSpaceKHR::DISPLAY_P3_NONLINEAR_EXT =>
                Ok(ColorSpace::DisplayP3NonLinear),
            vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT =>
                Ok(ColorSpace::ExtendedSrgbLinear),
            vk::ColorSpaceKHR::EXTENDED_SRGB_NONLINEAR_EXT =>
                Ok(ColorSpace::ExtendedSrgbNonLinear),
            vk::ColorSpaceKHR::DISPLAY_P3_LINEAR_EXT =>
                Ok(ColorSpace::DisplayP3Linear),

            vk::ColorSpaceKHR::BT709_LINEAR_EXT =>
                Ok(ColorSpace::Bt709Linear),
            vk::ColorSpaceKHR::BT709_NONLINEAR_EXT =>

                Ok(ColorSpace::Bt709NonLinear),
            vk::ColorSpaceKHR::BT2020_LINEAR_EXT =>
                Ok(ColorSpace::Bt2020Linear),

            vk::ColorSpaceKHR::HDR10_ST2084_EXT =>
                Ok(ColorSpace::Hdr10St2084),
            vk::ColorSpaceKHR::DOLBYVISION_EXT =>
                Ok(ColorSpace::DolbyVision),
            vk::ColorSpaceKHR::HDR10_HLG_EXT =>
                Ok(ColorSpace::Hlg),

            vk::ColorSpaceKHR::ADOBERGB_LINEAR_EXT =>
                Ok(ColorSpace::AdobeRgbLinear),
            vk::ColorSpaceKHR::ADOBERGB_NONLINEAR_EXT =>
                Ok(ColorSpace::AdobeRgbNonLinear),

            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PresenterColorMode {
    Sdr8,
    Sdr10,
}

impl PresenterColorMode {
    pub fn preferred_surface_format(self) -> (ImageFormat, ColorSpace) {
        match self {
            PresenterColorMode::Sdr8 => (
                ImageFormat::B8G8R8A8Unorm,
                ColorSpace::SrgbNonLinear,
            ),
            PresenterColorMode::Sdr10 => (
                ImageFormat::A2B10G10R10Unorm,
                ColorSpace::SrgbNonLinear,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PresenterSharingMode {
    Exclusive,
    Concurrent,
}

impl From<PresenterSharingMode> for vk::SharingMode {
    fn from(value: PresenterSharingMode) -> Self {
        match value {
            PresenterSharingMode::Exclusive => vk::SharingMode::EXCLUSIVE,
            PresenterSharingMode::Concurrent => vk::SharingMode::CONCURRENT,
        }
    }
}

impl From<PresenterSharingMode> for SharingMode {
    fn from(value: PresenterSharingMode) -> Self {
        match value {
            PresenterSharingMode::Exclusive => SharingMode::Exclusive,
            PresenterSharingMode::Concurrent => SharingMode::Concurrent(
                RequiredQueues::GRAPHICS | RequiredQueues::PRESENT
            ),
        }
    }
}

