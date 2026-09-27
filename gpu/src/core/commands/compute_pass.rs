use ash::vk;

use crate::prelude::*;
use super::recording::Recording;
use crate::context::Context;
use super::buffer::CommandError;

pub struct ComputePass<'rec, 'dev> {
    context: &'rec Context,
    recording: &'rec mut Recording<'dev>,
}

impl<'rec, 'dev> ComputePass<'rec, 'dev> {
    pub(crate) fn new(
        context: &'rec Context,
        recording: &'rec mut Recording<'dev>,
    ) -> Self {
        Self { context, recording }
    }

    pub fn bind_shader_object(
        &mut self,
        shader: &ShaderObjectHandle,
    ) -> Result<(), CommandError> {
        let ext = self.context.device.ext.shader_object.as_ref()
            .ok_or(CommandError::InvalidShaderObject)?;

        let (vk_shader, stage) = self.context.resources.shader_objects
            .with(shader, |s| (s.vk, s.stage))
            .map_err(|_| CommandError::InvalidShaderObject)?;

        let stage_flags = match stage {
            ShaderStage::Vertex   => vk::ShaderStageFlags::VERTEX,
            ShaderStage::Fragment => vk::ShaderStageFlags::FRAGMENT,
            ShaderStage::Compute  => vk::ShaderStageFlags::COMPUTE,
        };

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            ext.cmd_bind_shaders(
                self.recording.vk,
                &[stage_flags],
                &[vk_shader]
            );
        }

        Ok(())
    }

    pub fn bind_pipeline(
        &mut self,
        pipeline: &ComputePipelineHandle,
    ) -> Result<(), CommandError> {
        let vk_pipeline = self.context.resources.compute_pipelines
            .with(pipeline, |p| p.vk)
            .map_err(|_| CommandError::InvalidPipeline)?;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_bind_pipeline(
                self.recording.vk,
                vk::PipelineBindPoint::COMPUTE,
                vk_pipeline,
            );
        }

        Ok(())
    }

    pub fn bind_descriptor_sets(
        &mut self,
        layout: &PipelineLayoutHandle,
        first_set: u32,
        sets: &[DescriptorSetHandle],
        dynamic_offsets: &[u32],
    ) -> Result<(), CommandError> {
        let vk_layout = self.context.resources.pipeline_layouts
            .with(layout, |l| l.vk)
            .map_err(|_| CommandError::InvalidLayout)?;

        let vk_sets: Vec<vk::DescriptorSet> = sets.iter()
            .map(|h| self.context.resources.descriptor_sets.with(h, |s| s.vk))
            .collect::<Result<_, _>>()
            .map_err(|_| CommandError::InvalidDescriptorSet)?;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_bind_descriptor_sets(
                self.recording.vk,
                vk::PipelineBindPoint::COMPUTE,
                vk_layout,
                first_set,
                &vk_sets,
                dynamic_offsets,
            );
        }

        Ok(())
    }

    pub fn push_constants<T: Sized>(
        &mut self,
        layout: &PipelineLayoutHandle,
        offset: u32,
        data: &T,
    ) -> Result<(), CommandError> {
        let vk_layout = self.context.resources.pipeline_layouts
            .with(layout, |l| l.vk)
            .map_err(|_| CommandError::InvalidLayout)?;

        // SAFETY: `data` is a live reference to `size_of::<T>()` bytes. Callers must pass a
        // type without padding (plain `#[repr(C)]` data), or uninitialised bytes are read.
        let bytes = unsafe {
            std::slice::from_raw_parts(std::ptr::from_ref::<T>(data).cast::<u8>(), std::mem::size_of::<T>())
        };

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_push_constants(
                self.recording.vk,
                vk_layout,
                vk::ShaderStageFlags::COMPUTE,
                offset,
                bytes,
            );
        }

        Ok(())
    }

    pub fn dispatch(&mut self, group_count_x: u32, group_count_y: u32, group_count_z: u32) {
        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_dispatch(
                self.recording.vk,
                group_count_x,
                group_count_y,
                group_count_z
            );
        }
    }
}

