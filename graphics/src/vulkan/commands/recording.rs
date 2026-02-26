use std::sync::Arc;
use ash::vk;

use super::buffer::{CommandBuffer, CommandError};
use super::render_pass::{self, RenderPass};

use crate::types::*;
use crate::vulkan::device::Device;
use crate::context::Context;

pub struct Recording<'a> {
    device: &'a Arc<Device>,
    pub(crate) vk: vk::CommandBuffer,
}

impl<'a> Recording<'a> {
    pub(crate) fn new(device: &'a Arc<Device>, vk: vk::CommandBuffer) -> Self {
        Self { device, vk }
    }

    pub fn end(self) -> Result<CommandBuffer<'a>, CommandError> {
        unsafe {
            self.device.vk.end_command_buffer(self.vk)
                .map_err(CommandError::VulkanError)?;
        }
        Ok(CommandBuffer::new(self.device, self.vk))
    }

    pub fn pipeline_barrier(
        &mut self,
        context: &Context,
        image_barriers: &[ImageBarrier],
    ) -> Result<(), CommandError> {
        let vk_barriers: Vec<vk::ImageMemoryBarrier2> = image_barriers
            .iter()
            .map(|b| {
                let vk_image = context.resources.images
                    .with(&b.image, |img| img.vk)
                    .map_err(|_| CommandError::InvalidImage)?;

                Ok(vk::ImageMemoryBarrier2::default()
                    .src_stage_mask(b.src_stage.into())
                    .src_access_mask(b.src_access.into())
                    .dst_stage_mask(b.dst_stage.into())
                    .dst_access_mask(b.dst_access.into())
                    .old_layout(b.old_layout.into())
                    .new_layout(b.new_layout.into())
                    .image(vk_image)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: b.aspect.into(),
                        base_mip_level: b.base_mip,
                        level_count: b.mip_count,
                        base_array_layer: b.base_layer,
                        layer_count: b.layer_count,
                    }))
            })
            .collect::<Result<Vec<_>, CommandError>>()?;

        let dependency_info = vk::DependencyInfo::default()
            .image_memory_barriers(&vk_barriers);

        unsafe {
            self.device.vk.cmd_pipeline_barrier2(self.vk, &dependency_info);
        }

        Ok(())
    }

    pub fn begin_rendering<'rec>(
        &'rec mut self,
        context: &Context,
        rt: &RenderTargets,
    ) -> Result<RenderPass<'rec, 'a>, CommandError> {
        let color_attachments =
            render_pass::get_color_attachments(&context.resources, rt)?;
        let (depth_attachment, stencil_attachment) =
            render_pass::get_depth_stencil_attachments(&context.resources, rt)?;

        let mut rendering_info = vk::RenderingInfo::default()
            .render_area(rt.render_config.info.render_area.into())
            .layer_count(rt.render_config.info.layer_count)
            .view_mask(rt.render_config.info.view_mask)
            .color_attachments(color_attachments.as_slice());

        if let Some(ref depth) = depth_attachment {
            rendering_info = rendering_info.depth_attachment(depth);
        }

        if let Some(ref stencil) = stencil_attachment {
            rendering_info = rendering_info.stencil_attachment(stencil);
        }

        unsafe {
            self.device.vk.cmd_begin_rendering(self.vk, &rendering_info);
        }

        Ok(RenderPass::new(self.device, self))
    }

    pub fn blit_image(
        &mut self,
        context: &Context,
        src: &ImageHandle,
        src_layout: ImageLayout,
        dst: &ImageHandle,
        dst_layout: ImageLayout,
        regions: &[BlitRegion],
        filter: BlitFilter,
    ) -> Result<(), CommandError> {
        let src_image = context.resources.images
            .with(src, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let dst_image = context.resources.images
            .with(dst, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let vk_regions: Vec<vk::ImageBlit2> = regions.iter()
            .map(|r| r.into())
            .collect();

        let blit_info = vk::BlitImageInfo2::default()
            .src_image(src_image)
            .src_image_layout(src_layout.into())
            .dst_image(dst_image)
            .dst_image_layout(dst_layout.into())
            .regions(&vk_regions)
            .filter(filter.into());

        unsafe {
            self.device.vk.cmd_blit_image2(self.vk, &blit_info);
        }

        Ok(())
    }

    pub fn copy_image_to_buffer(
        &mut self,
        context: &Context,
        src: &ImageHandle,
        src_layout: ImageLayout,
        dst: &BufferHandle,
        regions: &[BufferImageCopy],
    ) -> Result<(), CommandError> {
        let src_image = context.resources.images
            .with(src, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let dst_buffer = context.resources.buffers
            .with(dst, |img| img.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        let vk_regions: Vec<vk::BufferImageCopy> =
            regions.iter().copied().map(Into::into).collect();

        unsafe {
            self.device.vk.cmd_copy_image_to_buffer(self.vk, src_image, src_layout.into(), dst_buffer, &vk_regions);
        }

        Ok(())
    }
}

