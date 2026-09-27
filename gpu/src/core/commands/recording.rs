use ash::vk;

use super::buffer::{CommandBuffer, CommandError};
use super::render_pass::{self, RenderPass};
use super::compute_pass::ComputePass;

use crate::prelude::*;
use crate::context::Context;

pub struct Recording<'a> {
    context: &'a Context,
    pub(crate) vk: vk::CommandBuffer,
}

impl<'a> Recording<'a> {
    pub(crate) fn new(
        context: &'a Context,
        vk: vk::CommandBuffer
    ) -> Self {
        Self { context, vk }
    }

    pub fn end(self) -> Result<CommandBuffer<'a>, CommandError> {
        // SAFETY: `self.vk` is in the recording state, and taking `self` by value ends it
        // exactly once.
        unsafe {
            self.context.device.vk.end_command_buffer(self.vk)
                .map_err(CommandError::VulkanError)?;
        }
        Ok(CommandBuffer::new(&self.context.device, self.vk))
    }

    pub fn pipeline_barrier(
        &mut self,
        image_barriers: &[ImageBarrier],
    ) -> Result<(), CommandError> {
        let vk_barriers: Vec<vk::ImageMemoryBarrier2> = image_barriers
            .iter()
            .map(|b| {
                let vk_image = self.context.resources.images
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

        // SAFETY: `self.vk` is in the recording state (begun in `CommandBuffer::begin`), and
        // `&mut self` externally synchronises it.
        unsafe {
            self.context.device.vk.cmd_pipeline_barrier2(self.vk, &dependency_info);
        }

        Ok(())
    }

    pub fn begin_rendering<'rec>(
        &'rec mut self,
        rt: &RenderTargets,
    ) -> Result<RenderPass<'rec, 'a>, CommandError> {
        let color_attachments =
            render_pass::get_color_attachments(&self.context.resources, rt)?;
        let (depth_attachment, stencil_attachment) =
            render_pass::get_depth_stencil_attachments(&self.context.resources, rt)?;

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

        // SAFETY: `self.vk` is in the recording state (begun in `CommandBuffer::begin`), and
        // `&mut self` externally synchronises it. `rendering_info` and its attachments outlive
        // the call.
        unsafe {
            self.context.device.vk.cmd_begin_rendering(self.vk, &rendering_info);
        }

        Ok(RenderPass::new(self.context, self))
    }

    pub fn begin_compute<'rec>(
        &'rec mut self,
    ) -> Result<ComputePass<'rec, 'a>, CommandError> {
        Ok(ComputePass::new(self.context, self))
    }

    pub fn blit_image(
        &mut self,
        info: BlitImageInfo,
    ) -> Result<(), CommandError> {
        let src_image = self.context.resources.images
            .with(info.src, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let dst_image = self.context.resources.images
            .with(info.dst, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let vk_regions: Vec<vk::ImageBlit2> = info.regions.iter()
            .map(std::convert::Into::into)
            .collect();

        let blit_info = vk::BlitImageInfo2::default()
            .src_image(src_image)
            .src_image_layout(info.src_layout.into())
            .dst_image(dst_image)
            .dst_image_layout(info.dst_layout.into())
            .regions(&vk_regions)
            .filter(info.filter.into());

        // SAFETY: `self.vk` is in the recording state (begun in `CommandBuffer::begin`), and
        // `&mut self` externally synchronises it.
        unsafe {
            self.context.device.vk.cmd_blit_image2(self.vk, &blit_info);
        }

        Ok(())
    }

    pub fn copy_buffer(
        &mut self,
        src:     &BufferHandle,
        dst:     &BufferHandle,
        regions: &[BufferCopy],
    ) -> Result<(), CommandError> {
        let src_buffer = self.context.resources.buffers
            .with(src, |b| b.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        let dst_buffer = self.context.resources.buffers
            .with(dst, |b| b.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        let vk_regions: Vec<vk::BufferCopy> =
            regions.iter().copied().map(Into::into).collect();

        // SAFETY: `self.vk` is in the recording state (begun in `CommandBuffer::begin`), and
        // `&mut self` externally synchronises it.
        unsafe {
            self.context.device.vk.cmd_copy_buffer(
                self.vk,
                src_buffer,
                dst_buffer,
                &vk_regions,
            );
        }

        Ok(())
    }

    pub fn copy_buffer_to_image(
        &mut self,
        src: &BufferHandle,
        dst: &ImageHandle,
        dst_layout: ImageLayout,
        regions: &[BufferImageCopy],
    ) -> Result<(), CommandError> {
        let src_buffer = self.context.resources.buffers
            .with(src, |b| b.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        let dst_image = self.context.resources.images
            .with(dst, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let vk_regions: Vec<vk::BufferImageCopy> =
            regions.iter().copied().map(Into::into).collect();

        // SAFETY: `self.vk` is in the recording state (begun in `CommandBuffer::begin`), and
        // `&mut self` externally synchronises it.
        unsafe {
            self.context.device.vk.cmd_copy_buffer_to_image(
                self.vk,
                src_buffer,
                dst_image,
                dst_layout.into(),
                &vk_regions,
            );
        }

        Ok(())
    }

    pub fn copy_image_to_buffer(
        &mut self,
        src: &ImageHandle,
        src_layout: ImageLayout,
        dst: &BufferHandle,
        regions: &[BufferImageCopy],
    ) -> Result<(), CommandError> {
        let src_image = self.context.resources.images
            .with(src, |img| img.vk)
            .map_err(|_| CommandError::InvalidImage)?;

        let dst_buffer = self.context.resources.buffers
            .with(dst, |img| img.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        let vk_regions: Vec<vk::BufferImageCopy> =
            regions.iter().copied().map(Into::into).collect();

        // SAFETY: `self.vk` is in the recording state (begun in `CommandBuffer::begin`), and
        // `&mut self` externally synchronises it.
        unsafe {
            self.context.device.vk.cmd_copy_image_to_buffer(self.vk, src_image, src_layout.into(), dst_buffer, &vk_regions);
        }

        Ok(())
    }
}

