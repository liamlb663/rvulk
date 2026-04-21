use std::{ffi::CString, sync::Arc};

use ash::vk;

use crate::{
    context::Context,
    core::device::Device,
    core::pipelines::shaders::ir::ShaderIr,
    prelude::*,
};

#[derive(Debug, thiserror::Error)]
pub enum ShaderObjectError {
    #[error("VK_EXT_shader_object is not enabled on this device")]
    ExtensionNotEnabled,
    #[error("Pipeline layout handle is invalid")]
    InvalidLayout,
    #[error("Shader object handle is invalid")]
    InvalidShaderObject,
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
    fn create(
        context: &Context,
        layout: &PipelineLayoutHandle,
        ir: &ShaderIr,
    ) -> Result<Self, ShaderObjectError> {
        let ext = context.device.ext.shader_object.as_ref()
            .ok_or(ShaderObjectError::ExtensionNotEnabled)?;

        let (set_layouts, push_constant_ranges) = context.resources.pipeline_layouts
            .with(layout, |l| (l.set_layouts.clone(), l.push_constant_ranges.clone()))
            .map_err(|_| ShaderObjectError::InvalidLayout)?;

        let entry = CString::new(ir.entry.as_str()).unwrap_or_default();

        let stage = match ir.stage {
            ShaderStage::Vertex   => vk::ShaderStageFlags::VERTEX,
            ShaderStage::Fragment => vk::ShaderStageFlags::FRAGMENT,
            ShaderStage::Compute  => vk::ShaderStageFlags::COMPUTE,
        };
        let next_stage = match ir.stage {
            ShaderStage::Vertex   => vk::ShaderStageFlags::FRAGMENT,
            ShaderStage::Fragment => vk::ShaderStageFlags::empty(),
            ShaderStage::Compute  => vk::ShaderStageFlags::empty(),
        };
        let code: &[u8] = unsafe {
            std::slice::from_raw_parts(ir.spirv.as_ptr() as *const u8, ir.spirv.len() * 4)
        };

        let create_info = vk::ShaderCreateInfoEXT::default()
            .stage(stage)
            .next_stage(next_stage)
            .code_type(vk::ShaderCodeTypeEXT::SPIRV)
            .code(code)
            .name(entry.as_c_str())
            .set_layouts(&set_layouts)
            .push_constant_ranges(&push_constant_ranges);

        let vk_shaders = unsafe {
            ext.create_shaders(&[create_info], None)
                .map_err(|(_, e)| ShaderObjectError::Create(e))?
        };

        Ok(Self {
            vk: vk_shaders[0],
            stage: ir.stage,
            device: Arc::clone(&context.device),
            name: None,
        })
    }

    pub fn new(
        context: &Context,
        layout: &PipelineLayoutHandle,
        ir: &ShaderIr,
    ) -> Result<ShaderObjectHandle, ShaderObjectError> {
        let shader = Self::create(context, layout, ir)?;
        Ok(context.resources.shader_objects.insert(shader))
    }

    pub fn named(
        context: &Context,
        layout: &PipelineLayoutHandle,
        ir: &ShaderIr,
        name: impl Into<String>,
    ) -> Result<ShaderObjectHandle, ShaderObjectError> {
        let mut shader = Self::create(context, layout, ir)?;

        let name = name.into();
        context.debug_utils.name_shader_object(&shader, &name);
        shader.name = Some(name);

        Ok(context.resources.shader_objects.insert(shader))
    }
}

impl Drop for ShaderObject {
    fn drop(&mut self) {
        if let Some(ext) = &self.device.ext.shader_object {
            unsafe { ext.destroy_shader(self.vk, None); }
        }
    }
}

pub struct ShaderObjectSet {
    pub shaders: Vec<ShaderObjectHandle>,
    pub name: Option<String>,
}

impl ShaderObjectSet {
    pub fn new(shaders: Vec<ShaderObjectHandle>, name: Option<String>) -> Self {
        Self { shaders, name }
    }
}

