use std::sync::Arc;

use ash::vk;

use crate::{
    context::Context,
    core::device::Device,
    core::pipelines::cache::PipelineCache,
    core::pipelines::shaders::ir::ShaderIr,
    prelude::*,
};

mod build;

#[derive(Debug, thiserror::Error)]
pub enum ShaderObjectError {
    #[error("VK_EXT_shader_object is not enabled on this device")]
    ExtensionNotEnabled,
    #[error("Pipeline layout handle is invalid")]
    InvalidLayout,
    #[error("Shader object handle is invalid")]
    InvalidShaderObject,
    #[error("Entry point name is not a valid C string (contains an interior nul byte)")]
    InvalidEntryPoint,
    #[error("Shader binary is not 16-byte aligned")]
    MisalignedBinary,
    #[error("Shader binary is incompatible with this device or driver")]
    IncompatibleBinary,
    #[error("Shader object creation failed: {0}")]
    Create(vk::Result),
}

pub struct ShaderObject {
    pub(crate) vk: vk::ShaderEXT,
    pub stage: ShaderStage,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl ShaderObject {
    pub fn binary_data(
        context: &Context,
        handle: &ShaderObjectHandle,
    ) -> Result<Vec<u8>, ShaderObjectError> {
        let vk = context.resources.shader_objects
            .with(handle, |s| s.vk)
            .map_err(|_| ShaderObjectError::InvalidShaderObject)?;

        build::binary_from_vkshader(context, vk)
    }

    pub fn new(
        context: &Context,
        layout: &PipelineLayoutHandle,
        ir: &ShaderIr,
        cache: Option<&PipelineCache>,
        name: &str,
    ) -> Result<ShaderObjectHandle, ShaderObjectError> {
        create(context, *layout, ir, cache, Some(name))
    }

    pub fn unnamed(
        context: &Context,
        layout: &PipelineLayoutHandle,
        ir: &ShaderIr,
        cache: Option<&PipelineCache>,
    ) -> Result<ShaderObjectHandle, ShaderObjectError> {
        create(context, *layout, ir, cache, None)
    }
}

fn create(
    context: &Context,
    layout: PipelineLayoutHandle,
    ir: &ShaderIr,
    cache: Option<&PipelineCache>,
    name: Option<&str>,
) -> Result<ShaderObjectHandle, ShaderObjectError> {
    let mut shader = build::create_cached(context, &layout, ir, cache)?;

    if let Some(name) = name {
        context.debug_utils.name_shader_object(&shader, name);
        shader.name = Some(name.to_owned());
    }

    Ok(context.resources.shader_objects.insert(shader))
}

impl Drop for ShaderObject {
    fn drop(&mut self) {
        if let Some(ext) = &self.device.ext.shader_object {
            // SAFETY: `self.vk` was created from this extension on `self.device`, which we keep
            // alive. The arena only drops us once the GPU timeline has passed the last frame
            // that used it.
            unsafe { ext.destroy_shader(self.vk, None); }
        }
    }
}

pub struct ShaderObjectSet {
    pub shaders: Vec<ShaderObjectHandle>,
    pub name: Option<String>,
}

impl ShaderObjectSet {
    #[must_use]
    pub fn new(shaders: Vec<ShaderObjectHandle>, name: Option<String>) -> Self {
        Self { shaders, name }
    }
}

