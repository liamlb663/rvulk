use std::sync::Arc;

use ash::vk;

use crate::core::device::Device;

#[derive(Debug, thiserror::Error)]
pub enum PipelineCacheError {
    #[error("Failed to create pipeline cache: {0}")]
    Create(vk::Result),
}

pub struct PipelineCache {
    pub(crate) vk: vk::PipelineCache,
    device: Arc<Device>,
}

impl PipelineCache {
    pub fn new(device: Arc<Device>, initial_data: Option<&[u8]>) -> Result<Self, PipelineCacheError> {
        let create_info = vk::PipelineCacheCreateInfo::default()
            .initial_data(initial_data.unwrap_or(&[]));

        let cache = unsafe {
            device.vk.create_pipeline_cache(&create_info, None)
                .map_err(PipelineCacheError::Create)?
        };

        Ok(Self { vk: cache, device })
    }

    pub fn data(&self) -> Vec<u8> {
        unsafe {
            self.device.vk.get_pipeline_cache_data(self.vk).unwrap_or_default()
        }
    }

    /// Merges `sources` into `self`
    pub fn merge(&self, sources: &[&PipelineCache]) -> Result<(), vk::Result> {
        let handles: Vec<vk::PipelineCache> = sources.iter().map(|c| c.vk).collect();
        unsafe { self.device.vk.merge_pipeline_caches(self.vk, &handles) }
    }
}

impl Drop for PipelineCache {
    fn drop(&mut self) {
        unsafe { self.device.vk.destroy_pipeline_cache(self.vk, None); }
    }
}
