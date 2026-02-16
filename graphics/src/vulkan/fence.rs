use std::sync::Arc;

use ash::vk;

use crate::context::Context;

#[derive(Debug, thiserror::Error)]
pub enum FenceError {
    #[error("Error creating fence: {0}")]
    Create(vk::Result),
}

pub struct Fence {
    pub(crate) vk: vk::Fence,
    context: Arc<Context>,
}

impl Fence {
    pub fn new(context: Arc<Context>) -> Result<Self, FenceError> {
        let info = vk::FenceCreateInfo::default()
            .flags(vk::FenceCreateFlags::SIGNALED);

        let fence = unsafe {
            context.device.vk.create_fence(&info, None)
                .map_err(FenceError::Create)?
        };

        Ok(Self {
            vk: fence,
            context
        })
    }
}

impl Drop for Fence {
    fn drop(&mut self) {
        unsafe { self.context.device.vk.destroy_fence(self.vk, None); }
    }

}

