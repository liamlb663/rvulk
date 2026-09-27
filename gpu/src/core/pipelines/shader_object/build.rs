use std::{ffi::CString, sync::Arc};

use ash::vk;

use crate::{
    context::Context,
    core::pipelines::cache::PipelineCache,
    core::pipelines::shaders::ir::ShaderIr,
    prelude::*,
};

use super::{ShaderObject, ShaderObjectError};

fn next_stage(stage: ShaderStage) -> vk::ShaderStageFlags {
    match stage {
        ShaderStage::Vertex => vk::ShaderStageFlags::FRAGMENT,
        ShaderStage::Fragment | ShaderStage::Compute => vk::ShaderStageFlags::empty(),
    }
}

pub fn binary_from_vkshader(context: &Context, vk: vk::ShaderEXT) -> Result<Vec<u8>, ShaderObjectError> {
    let ext = context.device.ext.shader_object.as_ref()
        .ok_or(ShaderObjectError::ExtensionNotEnabled)?;
    // SAFETY: `vk` is a live shader object created with this extension.
    unsafe { ext.get_shader_binary_data(vk) }
        .map_err(ShaderObjectError::Create)
}

fn create_with(
    context: &Context,
    layout: &PipelineLayoutHandle,
    ir: &ShaderIr,
    code_type: vk::ShaderCodeTypeEXT,
    code: &[u8],
) -> Result<ShaderObject, ShaderObjectError> {
    let ext = context.device.ext.shader_object.as_ref()
        .ok_or(ShaderObjectError::ExtensionNotEnabled)?;

    let entry = CString::new(ir.entry.as_str())
        .map_err(|_| ShaderObjectError::InvalidEntryPoint)?;

    if code_type == vk::ShaderCodeTypeEXT::BINARY && code.as_ptr().align_offset(16) != 0 {
        return Err(ShaderObjectError::MisalignedBinary);
    }

    let vk_shader = context.resources.pipeline_layouts
        .with(layout, |l| {
            let create_info = vk::ShaderCreateInfoEXT::default()
                .stage(ir.stage.into())
                .next_stage(next_stage(ir.stage))
                .code_type(code_type)
                .code(code)
                .name(entry.as_c_str())
                .set_layouts(&l.set_layouts)
                .push_constant_ranges(&l.push_constant_ranges);

            // SAFETY: `create_info` and everything it points to outlive the call.
            unsafe {
                ext.create_shaders(&[create_info], None)
                    .map(|shaders| shaders[0])
                    .map_err(|(_, e)| match e {
                        vk::Result::INCOMPATIBLE_SHADER_BINARY_EXT => ShaderObjectError::IncompatibleBinary,
                        other => ShaderObjectError::Create(other),
                    })
            }
        })
        .map_err(|_| ShaderObjectError::InvalidLayout)??;

    Ok(ShaderObject {
        vk: vk_shader,
        stage: ir.stage,
        device: Arc::clone(&context.device),
        name: None,
    })
}

pub fn create_cached(
    context: &Context,
    layout: &PipelineLayoutHandle,
    ir: &ShaderIr,
    cache: Option<&PipelineCache>,
) -> Result<ShaderObject, ShaderObjectError> {
    // Cache Hit
    if let Some(bytes) = cache.and_then(|c| c.shader_binary(ir)) {
        match create_with(context, layout, ir, vk::ShaderCodeTypeEXT::BINARY, &bytes) {
            Ok(shader) => return Ok(shader),
            Err(ShaderObjectError::IncompatibleBinary | ShaderObjectError::MisalignedBinary) => {} // Eat the error
            Err(e) => return Err(e),
        }
    }

    // Cache Miss
    // SAFETY: a `[u32]` is always a valid `[u8]` of four times the length, with looser
    // alignment.
    let code: &[u8] = unsafe {
        std::slice::from_raw_parts(ir.spirv.as_ptr().cast::<u8>(), ir.spirv.len() * 4)
    };
    let shader = create_with(context, layout, ir, vk::ShaderCodeTypeEXT::SPIRV, code)?;

    if let Some(cache) = cache
        && let Ok(bytes) = binary_from_vkshader(context, shader.vk)
    {
        cache.store_shader_binary(ir, bytes);
    }

    Ok(shader)
}

