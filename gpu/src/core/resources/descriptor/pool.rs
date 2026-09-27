use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device, prelude::*};

#[derive(Debug, thiserror::Error)]
pub enum DescriptorPoolError {
    #[error("Descriptor pool creation failed: {0}")]
    Create(vk::Result),
}

pub struct DescriptorPool {
    pub(crate) vk: vk::DescriptorPool,
    pub(crate) allow_individual_free: bool,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl DescriptorPool {
    pub fn new(context: &Context, info: &DescriptorPoolInfo) -> Result<DescriptorPoolHandle, DescriptorPoolError> {
        let pool_sizes: Vec<vk::DescriptorPoolSize> = info.pool_sizes.iter()
            .map(|s| vk::DescriptorPoolSize::default()
                .ty(s.descriptor_type.into())
                .descriptor_count(s.count))
            .collect();

        let mut flags = vk::DescriptorPoolCreateFlags::empty();
        if info.allow_individual_free {
            flags |= vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET;
        }
        if info.update_after_bind {
            flags |= vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND;
        }

        let create_info = vk::DescriptorPoolCreateInfo::default()
            .flags(flags)
            .max_sets(info.max_sets)
            .pool_sizes(&pool_sizes);

        // SAFETY: `create_info` and everything it points to outlive the call.
        let pool = unsafe {
            context.device.vk.create_descriptor_pool(&create_info, None)
                .map_err(DescriptorPoolError::Create)?
        };

        let descriptor_pool = Self {
            vk: pool,
            allow_individual_free: info.allow_individual_free,
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_descriptor_pool(&descriptor_pool, name);
        }

        Ok(context.resources.descriptor_pools.insert(descriptor_pool))
    }

    pub fn reset(&self) {
        // SAFETY: `self.vk` is a live pool. Callers reset it only when no set from it is still
        // in use by the GPU.
        unsafe {
            self.device.vk
                .reset_descriptor_pool(self.vk, vk::DescriptorPoolResetFlags::empty())
                .ok();
        }
    }
}

impl Drop for DescriptorPool {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from `self.device`, which we keep alive. The arena only
        // drops us once the GPU timeline has passed the last frame that used it. Sets are
        // collected before pools.
        unsafe { self.device.vk.destroy_descriptor_pool(self.vk, None); }
    }
}

