use std::sync::Arc;

use ash::vk;

use crate::core::device::Device;

use super::PipelineCacheError;

pub struct VanillaCache {
    vk: vk::PipelineCache,
    device: Arc<Device>,
}

impl VanillaCache {
    pub fn new(device: Arc<Device>, initial_data: Option<&[u8]>) -> Result<Self, PipelineCacheError> {
        let create_info = vk::PipelineCacheCreateInfo::default()
            .initial_data(initial_data.unwrap_or(&[]));

        // SAFETY: `create_info` and everything it points to outlive the call.
        let cache = unsafe {
            device.vk.create_pipeline_cache(&create_info, None)
                .map_err(PipelineCacheError::Create)?
        };

        Ok(Self { vk: cache, device })
    }

    pub(crate) fn vk(&self) -> vk::PipelineCache {
        self.vk
    }

    #[must_use]
    pub fn data(&self) -> Vec<u8> {
        // SAFETY: `self.vk` is a live cache created from `self.device`.
        unsafe {
            self.device.vk.get_pipeline_cache_data(self.vk).unwrap_or_default()
        }
    }

    pub fn merge(&self, sources: &[&VanillaCache]) -> Result<(), vk::Result> {
        let handles: Vec<vk::PipelineCache> = sources.iter().map(|c| c.vk).collect();
        // SAFETY: all handles are live caches created from the same device, and `self.vk` isn't
        // among the sources.
        unsafe { self.device.vk.merge_pipeline_caches(self.vk, &handles) }
    }
}

impl Drop for VanillaCache {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from `self.device`, which we keep alive, and is
        // destroyed only here.
        unsafe { self.device.vk.destroy_pipeline_cache(self.vk, None); }
    }
}

