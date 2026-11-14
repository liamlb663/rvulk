use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device};

#[derive(PartialEq, Eq, Debug, thiserror::Error)]
pub enum FenceError {
    #[error("Error creating fence: {0}")]
    Create(vk::Result),
    #[error("Wait timed out")]
    Timeout,
    #[error("Device was Lost")]
    DeviceLost,
    #[error("Unknown vulkan error: {0}")]
    Unknown(vk::Result)
}

pub struct Fence {
    pub(crate) vk: vk::Fence,
    device: Arc<Device>,
}

impl Fence {
    pub fn new(context: &Context, name: &str) -> Result<Self, FenceError> {
        create(context, Some(name))
    }

    pub fn unnamed(context: &Context) -> Result<Self, FenceError> {
        create(context, None)
    }

    pub fn reset(&self) -> Result<(), FenceError> {
        // SAFETY: `self.vk` is a live fence. Callers reset it only after it is signalled, never
        // while a submission still uses it.
        unsafe { self.device.vk.reset_fences(&[self.vk]) }
            .map_err(FenceError::Unknown)
    }

    pub fn wait(&self, timeout_ns: u64) -> Result<(), FenceError> {
        // SAFETY: `self.vk` is a live fence created from `self.device`.
        let result = unsafe { self.device.vk.wait_for_fences(&[self.vk], true, timeout_ns) };

        match result {
            Ok(ready) => Ok(ready),
            Err(vk::Result::TIMEOUT) => Err(FenceError::Timeout),
            Err(vk::Result::ERROR_DEVICE_LOST) => Err(FenceError::DeviceLost),
            Err(e) => Err(FenceError::Unknown(e)),
        }
    }

    #[inline]
    pub fn is_ready(&self) -> Result<bool, FenceError> {
        // SAFETY: `self.vk` is a live fence created from `self.device`.
        let result = unsafe { self.device.vk.get_fence_status(self.vk) };

        match result {
            Ok(ready) => Ok(ready),
            Err(vk::Result::ERROR_DEVICE_LOST) => Err(FenceError::DeviceLost),
            Err(e) => Err(FenceError::Unknown(e)),
        }
    }
}

impl Drop for Fence {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from `self.device`, which we keep alive. Owners wait on
        // the fence before dropping it.
        unsafe { self.device.vk.destroy_fence(self.vk, None); }
    }

}

fn create(context: &Context, name: Option<&str>) -> Result<Fence, FenceError> {
    let info = vk::FenceCreateInfo::default()
        .flags(vk::FenceCreateFlags::SIGNALED);

    // SAFETY: `info` and everything it points to outlive the call.
    let fence = unsafe {
        context.device.vk.create_fence(&info, None)
            .map_err(FenceError::Create)?
    };

    let output = Fence {
        vk: fence,
        device: Arc::clone(&context.device),
    };

    if let Some(name) = name {
        context.debug_utils.name_fence(&output, name);
    }

    Ok(output)
}
