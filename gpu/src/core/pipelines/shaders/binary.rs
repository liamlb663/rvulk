use std::sync::Arc;

use ash::vk;

use crate::core::pipelines::shaders::ir::ShaderIr;
use crate::core::device::Device;
use crate::prelude::*;
use crate::context::Context;

#[derive(Debug, thiserror::Error)]
pub enum ShaderBinaryError {
    #[error("Error creating shader binary: {0}")]
    Create(vk::Result),
}

pub struct ShaderBinary {
    pub stage: ShaderStage,
    pub entry: String,
    pub(crate) vk: vk::ShaderModule,
    device: Arc<Device>,
}

impl ShaderBinary {
    pub fn from_words(context: &Context, stage: ShaderStage, entry: String, code: &[u32]) -> Result<Self, ShaderBinaryError> {
        let create_info = vk::ShaderModuleCreateInfo::default()
            .code(code);

        // SAFETY: `create_info` and everything it points to outlive the call.
        let shader = unsafe {
            context.device.vk.create_shader_module(&create_info, None)
                .map_err(ShaderBinaryError::Create)?
        };

        Ok(Self { stage, entry, vk: shader, device: Arc::clone(&context.device) })
    }

    pub fn from_ir(context: &Context, ir: ShaderIr) -> Result<Self, ShaderBinaryError> {
        Self::from_words(context, ir.stage, ir.entry, &ir.spirv)
    }
}

impl Drop for ShaderBinary {
    fn drop(&mut self) {
        // SAFETY: `self.vk` was created from `self.device`. Shader modules may be destroyed
        // once the pipelines using them have been created.
        unsafe { self.device.vk.destroy_shader_module(self.vk, None); }
    }
}

