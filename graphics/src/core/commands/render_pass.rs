use std::sync::Arc;

use ash::vk;

use crate::prelude::*;
use crate::resource_store::ResourceStore;
use crate::context::Context;
use super::buffer::CommandError;
use super::recording::Recording;
use crate::core::device::Device;
use crate::core::pipelines::shader_object::ShaderObjectSet;

pub struct RenderPass<'rec, 'dev> {
    device: &'dev Arc<Device>,
    recording: &'rec mut Recording<'dev>,
}

impl<'rec, 'dev> RenderPass<'rec, 'dev> {
    pub(crate) fn new(device: &'dev Arc<Device>, recording: &'rec mut Recording<'dev>) -> Self {
        Self { device, recording }
    }

    pub fn bind_graphics_pipeline(
        &mut self,
        context: &Context,
        pipeline: &GraphicsPipelineHandle,
    ) -> Result<(), CommandError> {
        let vk_pipeline = context.resources.graphics_pipelines
            .with(pipeline, |p| p.vk)
            .map_err(|_| CommandError::InvalidPipeline)?;

        unsafe {
            self.device.vk.cmd_bind_pipeline(
                self.recording.vk,
                vk::PipelineBindPoint::GRAPHICS,
                vk_pipeline,
            );
        }

        Ok(())
    }

    pub fn set_viewport(&mut self, viewport: Viewport) {
        let vk_viewport: vk::Viewport = viewport.into();
        unsafe {
            self.device.vk.cmd_set_viewport(self.recording.vk, 0, &[vk_viewport]);
        }
    }

    pub fn set_scissor(&mut self, scissor: RenderArea) {
        let vk_scissor: vk::Rect2D = scissor.into();
        unsafe {
            self.device.vk.cmd_set_scissor(self.recording.vk, 0, &[vk_scissor]);
        }
    }

    pub fn bind_shader_object_set(
        &mut self,
        context: &Context,
        set: &ShaderObjectSet,
    ) -> Result<(), CommandError> {
        let ext = context.device.ext.shader_object.as_ref()
            .ok_or(CommandError::InvalidShaderObject)?;

        let mut stages: Vec<ash::vk::ShaderStageFlags> = Vec::with_capacity(set.shaders.len());
        let mut vk_shaders: Vec<ash::vk::ShaderEXT> = Vec::with_capacity(set.shaders.len());

        for handle in &set.shaders {
            let (vk, stage) = context.resources.shader_objects
                .with(handle, |s| (s.vk, s.stage))
                .map_err(|_| CommandError::InvalidShaderObject)?;

            stages.push(match stage {
                ShaderStage::Vertex   => ash::vk::ShaderStageFlags::VERTEX,
                ShaderStage::Fragment => ash::vk::ShaderStageFlags::FRAGMENT,
            });
            vk_shaders.push(vk);
        }

        unsafe {
            ext.cmd_bind_shaders(self.recording.vk, &stages, &vk_shaders);
        }

        Ok(())
    }

    pub fn draw(&mut self, vertex_count: u32, instance_count: u32, first_vertex: u32, first_instance: u32) {
        unsafe {
            self.device.vk.cmd_draw(
                self.recording.vk,
                vertex_count,
                instance_count,
                first_vertex,
                first_instance,
            );
        }
    }

    pub fn draw_indexed(
        &mut self,
        index_count: u32,
        instance_count: u32,
        first_index: u32,
        vertex_offset: i32,
        first_instance: u32,
    ) {
        unsafe {
            self.device.vk.cmd_draw_indexed(
                self.recording.vk,
                index_count,
                instance_count,
                first_index,
                vertex_offset,
                first_instance,
            );
        }
    }
}

impl<'rec, 'dev> Drop for RenderPass<'rec, 'dev> {
    fn drop(&mut self) {
        unsafe { self.device.vk.cmd_end_rendering(self.recording.vk); }
    }
}

// Attachment helpers

pub(super) fn get_color_attachments<'a>(rs: &ResourceStore, rt: &'a RenderTargets) -> Result<Vec<vk::RenderingAttachmentInfo<'a>>, CommandError> {
    let cfg_len = rt.render_config.colors.len();
    let bind_len = rt.colors.len();

    if cfg_len != bind_len {
        return Err(CommandError::ColorCountMismatch { configs: cfg_len, binds: bind_len });
    }

    let mut out = Vec::with_capacity(cfg_len);

    for (i, (cfg, bind)) in rt.render_config.colors.iter().zip(rt.colors.iter()).enumerate() {
        let image_view: vk::ImageView = match &bind.view {
            Some(h) => rs.image_views
                .with(h, |iv| iv.vk)
                .map_err(|_| CommandError::InvalidColorView { index: i }),
            None => Ok(vk::ImageView::null()),
        }?;

        let mut att = vk::RenderingAttachmentInfo::default()
            .image_view(image_view)
            .image_layout(ImageLayout::Attachment.into())
            .load_op(cfg.load.into())
            .store_op(cfg.store.into());

        if cfg.load == LoadOp::Clear {
            att = match bind.clear {
                Some(clear) => att.clear_value(clear.into()),
                None => att.clear_value(vk::ClearValue::default()),
            };
        }

        if let Some(cfg_mode) = cfg.resolve {
            let bind = bind.resolve.as_ref().ok_or(CommandError::MissingColorResolve { index: i })?;

            let mode = bind.mode_override.unwrap_or(cfg_mode);

            let resolve_view = rs.image_views
                .with(&bind.view, |iv| iv.vk)
                .map_err(|_| CommandError::InvalidColorResolve { index: i })?;

            att = att
                .resolve_mode(mode.into())
                .resolve_image_view(resolve_view)
                .resolve_image_layout(ImageLayout::Attachment.into());
        }

        out.push(att);
    }

    Ok(out)
}

pub(super) fn get_depth_stencil_attachments<'a>(
    rs: &ResourceStore,
    rt: &'a RenderTargets,
) -> Result<
    (
        Option<vk::RenderingAttachmentInfo<'a>>,
        Option<vk::RenderingAttachmentInfo<'a>>,
    ),
    CommandError
> {
    let cfg = match rt.render_config.depth_stencil.as_ref() {
        Some(cfg) => cfg,
        None => return Ok((None, None)),
    };

    let bind = match rt.depth_stencil.as_ref() {
        Some(bind) => bind,
        None => return Ok((None, None)),
    };

    let image_view = rs.image_views
        .with(&bind.view, |iv| iv.vk)
        .map_err(|_| CommandError::InvalidDepthStencilView)?;

    let base = vk::RenderingAttachmentInfo::default()
        .image_view(image_view)
        .image_layout(ImageLayout::Attachment.into());

    // Depth
    let mut depth = base
        .load_op(cfg.depth_load.into())
        .store_op(cfg.depth_store.into());

    if cfg.depth_load == LoadOp::Clear {
        depth = match bind.clear {
            Some(clear) => depth.clear_value(clear.into()),
            None => depth.clear_value(vk::ClearValue::default()),
        };
    }

    // Stencil
    let mut stencil = base
        .load_op(cfg.stencil_load.into())
        .store_op(cfg.stencil_store.into());

    if cfg.stencil_load == LoadOp::Clear {
        stencil = match bind.clear {
            Some(clear) => stencil.clear_value(clear.into()),
            None => stencil.clear_value(vk::ClearValue::default()),
        };
    }

    // Resolve
    if let Some(cfg_resolve) = &cfg.resolve {
        let bind_resolve = bind
            .resolve
            .as_ref()
            .ok_or(CommandError::MissingDepthStencilResolve)?;

        let resolve_view = rs.image_views
            .with(&bind_resolve.view, |iv| iv.vk)
            .map_err(|_| CommandError::InvalidDepthStencilResolve)?;

        let depth_mode = bind_resolve.mode_override.unwrap_or(cfg_resolve.depth_mode);
        let stencil_mode = bind_resolve.mode_override.unwrap_or(cfg_resolve.stencil_mode);

        depth = depth
            .resolve_image_view(resolve_view)
            .resolve_image_layout(ImageLayout::Attachment.into())
            .resolve_mode(depth_mode.into());

        stencil = stencil
            .resolve_image_view(resolve_view)
            .resolve_image_layout(ImageLayout::Attachment.into())
            .resolve_mode(stencil_mode.into());
    }

    // Drop useless attachments
    let depth = if cfg.depth_load == LoadOp::Discard && cfg.depth_store == StoreOp::Discard {
        None
    } else {
        Some(depth)
    };

    let stencil = if cfg.stencil_load == LoadOp::Discard && cfg.stencil_store == StoreOp::Discard {
        None
    } else {
        Some(stencil)
    };

    Ok((depth, stencil))
}

