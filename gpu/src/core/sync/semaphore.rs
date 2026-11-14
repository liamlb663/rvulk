use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device};

#[derive(Debug, thiserror::Error)]
pub enum SemaphoreError {
    #[error("Error creating semaphore: {0}")]
    Create(vk::Result),
}

// ---------- BinarySemaphore ----------

pub struct BinarySemaphore {
    pub(crate) vk: vk::Semaphore,
    context: Arc<Context>,
}

impl BinarySemaphore {
    pub fn new(context: &Arc<Context>, name: &str) -> Result<Self, SemaphoreError> {
        create_binary(context, Some(name))
    }

    pub fn unnamed(context: &Arc<Context>) -> Result<Self, SemaphoreError> {
        create_binary(context, None)
    }
}

impl Drop for BinarySemaphore {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from our context's device, which we keep alive. Owners
        // idle the device before dropping semaphores.
        unsafe { self.context.device.vk.destroy_semaphore(self.vk, None); }
    }

}

// ---------- TimelineSemaphore ----------

pub struct TimelineSemaphore {
    pub(crate) vk: vk::Semaphore,
    device: Arc<Device>,
}

impl TimelineSemaphore {
    pub fn new(context: &Context, initial_value: u64, name: &str) -> Result<Self, SemaphoreError> {
        create_timeline(context, initial_value, Some(name))
    }

    pub fn unnamed(context: &Context, initial_value: u64) -> Result<Self, SemaphoreError> {
        create_timeline(context, initial_value, None)
    }

    pub fn counter_value(&self) -> Result<u64, vk::Result> {
        // SAFETY: `self.vk` is a live timeline semaphore created from `self.device`.
        unsafe { self.device.vk.get_semaphore_counter_value(self.vk) }
    }

    pub fn signal(&self, value: u64) -> Result<(), vk::Result> {
        let info = vk::SemaphoreSignalInfo::default()
            .semaphore(self.vk)
            .value(value);

        // SAFETY: `info` refers to our live timeline semaphore. Vulkan checks the value is
        // increasing.
        unsafe { self.device.vk.signal_semaphore(&info) }
    }

    pub fn wait(&self, value: u64, timeout_ns: u64) -> Result<(), vk::Result> {
        let semaphores = &[self.vk];
        let values = &[value];

        let info = vk::SemaphoreWaitInfo::default()
            .semaphores(semaphores)
            .values(values);

        // SAFETY: `info` and the arrays it points to outlive the call, and refer to our live
        // timeline semaphore.
        unsafe { self.device.vk.wait_semaphores(&info, timeout_ns) }
    }
}

impl Drop for TimelineSemaphore {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from `self.device`, which we keep alive. Owners idle
        // the device before dropping semaphores.
        unsafe { self.device.vk.destroy_semaphore(self.vk, None); }
    }

}

fn create_binary(context: &Arc<Context>, name: Option<&str>) -> Result<BinarySemaphore, SemaphoreError> {
    let info = vk::SemaphoreCreateInfo::default();

    // SAFETY: `info` and everything it points to outlive the call.
    let sema = unsafe {
        context.device.vk.create_semaphore(&info, None)
            .map_err(SemaphoreError::Create)?
    };

    let sema = BinarySemaphore {
        vk: sema,
        context: Arc::clone(context),
    };

    if let Some(name) = name {
        context.debug_utils.name_binary_semaphore(&sema, name);
    }

    Ok(sema)
}

fn create_timeline(context: &Context, initial_value: u64, name: Option<&str>) -> Result<TimelineSemaphore, SemaphoreError> {
    let mut type_info = vk::SemaphoreTypeCreateInfo::default()
        .semaphore_type(vk::SemaphoreType::TIMELINE)
        .initial_value(initial_value);

    let info = vk::SemaphoreCreateInfo::default()
        .push_next(&mut type_info);

    // SAFETY: `info` and everything it points to outlive the call. That includes the
    // timeline type info.
    let sema = unsafe {
        context.device.vk.create_semaphore(&info, None)
            .map_err(SemaphoreError::Create)?
    };

    let sema = TimelineSemaphore {
        vk: sema,
        device: Arc::clone(&context.device),
    };

    if let Some(name) = name {
        context.debug_utils.name_timeline_semaphore(&sema, name);
    }

    Ok(sema)
}

