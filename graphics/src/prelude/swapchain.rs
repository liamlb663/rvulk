use ash::vk;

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

