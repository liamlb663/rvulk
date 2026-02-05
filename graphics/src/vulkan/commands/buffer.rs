use std::sync::Arc;
use ash::vk;

use super::active_render_pass;
use super::active_render_pass::ActiveRenderingPass;

use crate::types::*;
use crate::vulkan::device::Device;
use crate::context::Context;

#[derive(Debug, thiserror::Error)]
pub enum CommandBufferError {
    #[error("Incorrect amount of bindings provided configs={configs}, binds={binds}")]
    ColorCountMismatch { configs: usize, binds: usize },
    #[error("Color attachment image view handle was provided but not found (index {index})")]
    InvalidColorView { index: usize },
    #[error("Resolve is configured for color attachment {index}, but no resolve binding was provided")]
    MissingColorResolve { index: usize },
    #[error("Color resolve image view handle was provided but not found (index {index})")]
    InvalidColorResolve { index: usize },
    #[error("Depth/stencil image view handle was provided but not found")]
    InvalidDepthStencilView,
    #[error("Depth/stencil resolve is configured, but no resolve binding was provided")]
    MissingDepthStencilResolve,
    #[error("Depth/stencil resolve image view handle was provided but not found")]
    InvalidDepthStencilResolve,
}

pub struct CommandBuffer<'a> {
    device: &'a Arc<Device>,
    pub(crate) vk: vk::CommandBuffer,
}

impl<'a> CommandBuffer<'a> {
    pub(crate) fn new(device: &'a Arc<Device>, vk: vk::CommandBuffer) -> Self {
        Self { device, vk }
    }

    pub fn begin(
        &mut self,
        //flags: vk::CommandBufferUsageFlags,
        //inheritance: Option<&vk::CommandBufferInheritanceInfo>,
    ) -> Result<(), vk::Result> {
        let info = vk::CommandBufferBeginInfo::default();//.flags(flags);
        //if let Some(inh) = inheritance {
        //    info = info.inheritance_info(inh);
        //}
        unsafe { self.device.vk.begin_command_buffer(self.vk, &info) }
    }

    pub fn end(&mut self) -> Result<(), vk::Result> {
        unsafe { self.device.vk.end_command_buffer(self.vk) }
    }

    pub fn begin_rendering<'b>(
        &'b mut self,
        context: &Context,
        rt: &RenderTargets,
    ) -> Result<ActiveRenderingPass<'b, 'a>, CommandBufferError> {
        let color_attachments =
            active_render_pass::get_color_attachments(&context.resources, rt)?;
        let (depth_attachment, stencil_attachment) =
            active_render_pass::get_depth_stencil_attachments(&context.resources, rt)?;

        let mut rendering_info = vk::RenderingInfo::default()    // TODO: Look at flags and secondary buffers
            .render_area(rt.render_config.info.render_area.into())
            .layer_count(rt.render_config.info.layer_count)
            .view_mask(rt.render_config.info.view_mask)
            .color_attachments(color_attachments.as_slice());

        if let Some(ref depth_attachment) = depth_attachment {
            rendering_info = rendering_info.depth_attachment(depth_attachment);
        }

        if let Some(ref stencil_attachment) = stencil_attachment {
            rendering_info = rendering_info.stencil_attachment(stencil_attachment);
        }

        unsafe {
            self.device.vk.cmd_begin_rendering(self.vk, &rendering_info);
        }

        Ok(ActiveRenderingPass::new(&self.device, self))
    }
}

