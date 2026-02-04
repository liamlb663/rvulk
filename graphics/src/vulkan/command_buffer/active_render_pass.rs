use std::sync::Arc;

use ash::vk;

use crate::types::*;
use crate::resource_store::ResourceStore;
use crate::vulkan::command_buffer::{CommandBuffer, CommandBufferError};
use crate::vulkan::device::Device;

pub struct ActiveRenderingPass<'cb, 'dev> {
    device: &'dev Arc<Device>,
    command_buffer: &'cb mut CommandBuffer<'dev>,
}

impl<'cb, 'dev> ActiveRenderingPass<'cb, 'dev> {
    pub(crate) fn new(device: &'dev Arc<Device>, command_buffer: &'cb mut CommandBuffer<'dev>) -> Self {
        Self { device, command_buffer }
    }
}

impl<'cb, 'dev> Drop for ActiveRenderingPass<'cb, 'dev> {
    fn drop(&mut self) {
        unsafe { self.device.vk.cmd_end_rendering(self.command_buffer.vk); }
    }
}

pub(super) fn get_color_attachments<'a>(rs: &ResourceStore, rt: &'a RenderTargets) -> Result<Vec<vk::RenderingAttachmentInfo<'a>>, CommandBufferError> {
    let cfg_len = rt.render_config.colors.len();
    let bind_len = rt.colors.len();

    if cfg_len != bind_len {
        return Err(CommandBufferError::ColorCountMismatch { configs: cfg_len, binds: bind_len });
    }

    let mut out = Vec::with_capacity(cfg_len);

    for (i, (cfg, bind)) in rt.render_config.colors.iter().zip(rt.colors.iter()).enumerate() {
        let image_view: vk::ImageView = match &bind.view {
            Some(h) => rs.image_views
                .with(&h, |iv| iv.vk)
                .map_err(|_| CommandBufferError::InvalidColorView { index: i }),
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
            let bind = bind.resolve.as_ref().ok_or(CommandBufferError::MissingColorResolve { index: i })?;

            let mode = bind.mode_override.unwrap_or(cfg_mode);

            let resolve_view = rs.image_views
                .with(&bind.view, |iv| iv.vk)
                .map_err(|_| CommandBufferError::InvalidColorResolve { index: i })?;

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
    CommandBufferError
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
        .map_err(|_| CommandBufferError::InvalidDepthStencilView)?;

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
            .ok_or(CommandBufferError::MissingDepthStencilResolve)?;

        let resolve_view = rs.image_views
            .with(&bind_resolve.view, |iv| iv.vk)
            .map_err(|_| CommandBufferError::InvalidDepthStencilResolve)?;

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

