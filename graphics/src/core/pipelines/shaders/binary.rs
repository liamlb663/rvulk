use ash::vk;

use crate::core::pipelines::shaders::ir::ShaderIr;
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

    pub(crate) _vk: vk::ShaderModule,
}

impl ShaderBinary {
    pub fn from_words(context: &Context, stage: ShaderStage, entry: String, code: &[u32]) -> Result<Self, ShaderBinaryError> {
        let create_info = vk::ShaderModuleCreateInfo::default()
            .code(code);

        let shader = unsafe {
            context.device.vk.create_shader_module(&create_info, None)
                .map_err(ShaderBinaryError::Create)?
        };

        Ok(Self { stage, entry, _vk: shader })
    }

    pub fn from_ir(context: &Context, ir: ShaderIr) -> Result<Self, ShaderBinaryError> {
        Self::from_words(context, ir.stage, ir.entry, &ir.spirv)
    }
}

