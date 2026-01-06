use ash::vk;
use crate::types::{RequiredQueues, SharingMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwapchainSharingMode {
    Exclusive,
    Concurrent,
}

impl From<SwapchainSharingMode> for vk::SharingMode {
    fn from(value: SwapchainSharingMode) -> Self {
        match value {
            SwapchainSharingMode::Exclusive => vk::SharingMode::EXCLUSIVE,
            SwapchainSharingMode::Concurrent => vk::SharingMode::CONCURRENT,
        }
    }
}

impl From<SwapchainSharingMode> for SharingMode {
    fn from(value: SwapchainSharingMode) -> Self {
        match value {
            SwapchainSharingMode::Exclusive => SharingMode::Exclusive,
            SwapchainSharingMode::Concurrent => SharingMode::Concurrent(
                RequiredQueues::GRAPHICS | RequiredQueues::PRESENT
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwapchainColorMode {
    Sdr8,
    Sdr10,
}

impl SwapchainColorMode {
    pub fn preferred_surface_format(self) -> (vk::Format, vk::ColorSpaceKHR) {
        match self {
            SwapchainColorMode::Sdr8 => (
                vk::Format::B8G8R8A8_UNORM,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
            SwapchainColorMode::Sdr10 => (
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwapchainPresentMode {
    Fifo,
    Mailbox,
    Immediate,
    RelaxedFifo,
}

impl From<SwapchainPresentMode> for vk::PresentModeKHR {
    fn from(mode: SwapchainPresentMode) -> Self {
        match mode {
            SwapchainPresentMode::Fifo => vk::PresentModeKHR::FIFO,
            SwapchainPresentMode::Mailbox => vk::PresentModeKHR::MAILBOX,
            SwapchainPresentMode::Immediate => vk::PresentModeKHR::IMMEDIATE,
            SwapchainPresentMode::RelaxedFifo => vk::PresentModeKHR::FIFO_RELAXED,
        }
    }
}

impl TryFrom<vk::PresentModeKHR> for SwapchainPresentMode {
    type Error = ();

    fn try_from(mode: vk::PresentModeKHR) -> Result<Self, Self::Error> {
        match mode {
            vk::PresentModeKHR::FIFO => Ok(SwapchainPresentMode::Fifo),
            vk::PresentModeKHR::MAILBOX => Ok(SwapchainPresentMode::Mailbox),
            vk::PresentModeKHR::IMMEDIATE => Ok(SwapchainPresentMode::Immediate),
            vk::PresentModeKHR::FIFO_RELAXED => Ok(SwapchainPresentMode::RelaxedFifo),

            _ => Err(()),
        }
    }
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

