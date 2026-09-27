use std::{ffi::CString, sync::Arc};

use ash::vk;

use crate::{
    context::Context,
    core::{device::Device, pipelines::{cache::PipelineCache, shaders::binary::ShaderBinary}},
    prelude::*,
};

#[derive(Debug, thiserror::Error)]
pub enum ComputePipelineError {
    #[error("Pipeline creation failed: {0}")]
    Create(vk::Result),
    #[error("Pipeline layout handle is invalid")]
    InvalidLayout,
}

pub struct ComputePipeline {
    pub(crate) vk: vk::Pipeline,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl ComputePipeline {
    pub fn new(
        context: &Context,
        info: &ComputePipelineInfo,
        shader: &ShaderBinary,
        cache: Option<&PipelineCache>,
    ) -> Result<ComputePipelineHandle, ComputePipelineError> {
        let vk_layout = context.resources.pipeline_layouts
            .with(&info.layout, |l| l.vk)
            .map_err(|_| ComputePipelineError::InvalidLayout)?;

        let entry = CString::new(shader.entry.as_str()).unwrap_or_default();

        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(shader.vk)
            .name(entry.as_c_str());

        let create_info = vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(vk_layout);

        // SAFETY: `create_info` and everything it points to outlive the call.
        let pipeline = unsafe {
            context.device.vk
                .create_compute_pipelines(
                    cache.map_or(vk::PipelineCache::null(), super::cache::PipelineCache::vk_pipeline_cache),
                    &[create_info],
                    None,
                )
                .map_err(|(_, e)| ComputePipelineError::Create(e))?
        };

        let compute_pipeline = Self {
            vk: pipeline[0],
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_compute_pipeline(&compute_pipeline, name);
        }

        Ok(context.resources.compute_pipelines.insert(compute_pipeline))
    }
}

impl Drop for ComputePipeline {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from `self.device`, which we keep alive. The arena only
        // drops us once the GPU timeline has passed the last frame that used it.
        unsafe { self.device.vk.destroy_pipeline(self.vk, None); }
    }
}

