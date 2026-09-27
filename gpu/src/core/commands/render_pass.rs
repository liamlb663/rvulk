use ash::vk;

use crate::prelude::*;
use crate::resource_store::ResourceStore;
use crate::context::Context;
use super::buffer::CommandError;
use super::recording::Recording;
use crate::core::pipelines::shader_object::ShaderObjectSet;
use crate::prelude::VertexLayout;

pub struct RenderPass<'rec, 'dev> {
    context: &'rec Context,
    pub(crate) recording: &'rec mut Recording<'dev>,
}

impl<'rec, 'dev> RenderPass<'rec, 'dev> {
    pub(crate) fn new(
        context: &'rec Context,
        recording: &'rec mut Recording<'dev>,
    ) -> Self {
        Self { context, recording }
    }

    pub fn bind_graphics_pipeline(
        &mut self,
        pipeline: &GraphicsPipelineHandle,
    ) -> Result<(), CommandError> {
        let vk_pipeline = self.context.resources.graphics_pipelines
            .with(pipeline, |p| p.vk)
            .map_err(|_| CommandError::InvalidPipeline)?;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_bind_pipeline(
                self.recording.vk,
                vk::PipelineBindPoint::GRAPHICS,
                vk_pipeline,
            );
        }

        Ok(())
    }

    pub fn bind_shader_object_set(
        &mut self,
        set: &ShaderObjectSet,
    ) -> Result<(), CommandError> {
        let ext = self.context.device.ext.shader_object.as_ref()
            .ok_or(CommandError::InvalidShaderObject)?;

        let mut stages: Vec<ash::vk::ShaderStageFlags> = Vec::with_capacity(set.shaders.len());
        let mut vk_shaders: Vec<ash::vk::ShaderEXT> = Vec::with_capacity(set.shaders.len());

        for handle in &set.shaders {
            let (vk, stage) = self.context.resources.shader_objects
                .with(handle, |s| (s.vk, s.stage))
                .map_err(|_| CommandError::InvalidShaderObject)?;

            stages.push(match stage {
                ShaderStage::Vertex   => ash::vk::ShaderStageFlags::VERTEX,
                ShaderStage::Fragment => ash::vk::ShaderStageFlags::FRAGMENT,
                ShaderStage::Compute  => ash::vk::ShaderStageFlags::COMPUTE,
            });
            vk_shaders.push(vk);
        }

        // SAFETY: `self.recording` is in the recording state for the lifetime of
        // the pass, and `stages`/`vk_shaders` are the same length.
        unsafe { ext.cmd_bind_shaders(self.recording.vk, &stages, &vk_shaders) };

        if let Some(vi_ext) = &self.context.device.ext.vertex_input_dynamic_state {
            // SAFETY: `self.recording` is in the recording state.
            unsafe { vi_ext.cmd_set_vertex_input(self.recording.vk, &[], &[]) };
        }

        Ok(())
    }

    #[allow(clippy::multiple_unsafe_ops_per_block)]
    pub fn set_dynamic_state(&mut self, state: &DynamicState) {
        // I got a little lazy with this function
        let cmd = self.recording.vk;
        let dev = &self.context.device.vk;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it. Every command below only sets dynamic state.
        unsafe {
            if let Some(v) = state.viewport {
                dev.cmd_set_viewport_with_count(cmd, &[v.into()]);
            }
            if let Some(s) = state.scissor {
                dev.cmd_set_scissor_with_count(cmd, &[s.into()]);
            }
            if let Some(w) = state.line_width {
                dev.cmd_set_line_width(cmd, w);
            }
            if let Some(b) = state.depth_bias {
                dev.cmd_set_depth_bias(cmd, b.constant_factor, b.clamp, b.slope_factor);
            }
            if let Some(c) = state.blend_constants {
                dev.cmd_set_blend_constants(cmd, &c);
            }
            if let Some((min, max)) = state.depth_bounds {
                dev.cmd_set_depth_bounds(cmd, min, max);
            }
            if let Some(m) = state.cull_mode {
                dev.cmd_set_cull_mode(cmd, m.into());
            }
            if let Some(f) = state.front_face {
                dev.cmd_set_front_face(cmd, f.into());
            }
            if let Some(t) = state.primitive_topology {
                dev.cmd_set_primitive_topology(cmd, t.into());
            }
            if let Some(e) = state.depth_test_enable {
                dev.cmd_set_depth_test_enable(cmd, e);
            }
            if let Some(e) = state.depth_write_enable {
                dev.cmd_set_depth_write_enable(cmd, e);
            }
            if let Some(op) = state.depth_compare_op {
                dev.cmd_set_depth_compare_op(cmd, op.into());
            }
            if let Some(e) = state.stencil_test_enable {
                dev.cmd_set_stencil_test_enable(cmd, e);
            }
            if let Some(s) = &state.stencil_op {
                for (face, op) in [(vk::StencilFaceFlags::FRONT, &s.front), (vk::StencilFaceFlags::BACK, &s.back)] {
                    dev.cmd_set_stencil_op(
                        cmd, face,
                        op.fail_op.into(), op.pass_op.into(), op.depth_fail_op.into(), op.compare_op.into(),
                    );
                }
            }
            if let Some(e) = state.rasterizer_discard_enable {
                dev.cmd_set_rasterizer_discard_enable(cmd, e);
            }
            if let Some(e) = state.primitive_restart_enable {
                dev.cmd_set_primitive_restart_enable(cmd, e);
            }
            if let Some(e) = state.depth_bias_enable {
                dev.cmd_set_depth_bias_enable(cmd, e);
            }

            if let Some(ext3) = &self.context.device.ext.extended_dynamic_state3 {
                if let Some(m) = state.polygon_mode {
                    ext3.cmd_set_polygon_mode(cmd, m.into());
                }
                if let Some(s) = state.rasterization_samples {
                    let samples: vk::SampleCountFlags = s.into();
                    let mask = state.sample_mask.unwrap_or(u32::MAX);
                    ext3.cmd_set_rasterization_samples(cmd, samples);
                    ext3.cmd_set_sample_mask(cmd, samples, &[mask]);
                }
                if let Some(enables) = &state.color_blend_enables {
                    let vk_enables: Vec<vk::Bool32> = enables.iter().map(|&e| e.into()).collect();
                    ext3.cmd_set_color_blend_enable(cmd, 0, &vk_enables);
                }
                if let Some(equations) = &state.color_blend_equations {
                    let vk_equations: Vec<vk::ColorBlendEquationEXT> = equations.iter()
                        .map(|a| vk::ColorBlendEquationEXT {
                            src_color_blend_factor: a.src_color.into(),
                            dst_color_blend_factor: a.dst_color.into(),
                            color_blend_op: a.color_op.into(),
                            src_alpha_blend_factor: a.src_alpha.into(),
                            dst_alpha_blend_factor: a.dst_alpha.into(),
                            alpha_blend_op: a.alpha_op.into(),
                        })
                        .collect();
                    ext3.cmd_set_color_blend_equation(cmd, 0, &vk_equations);
                }
                if let Some(masks) = &state.color_write_masks {
                    let vk_masks: Vec<vk::ColorComponentFlags> = masks.iter().map(|&m| m.into()).collect();
                    ext3.cmd_set_color_write_mask(cmd, 0, &vk_masks);
                }
                if let Some(e) = state.alpha_to_coverage_enable {
                    ext3.cmd_set_alpha_to_coverage_enable(cmd, e);
                }
                if let Some(e) = state.logic_op_enable {
                    ext3.cmd_set_logic_op_enable(cmd, e);
                }
            }
        }
    }

    pub fn set_vertex_input(&mut self, layout: &VertexLayout) {
        if let Some(vi_ext) = &self.context.device.ext.vertex_input_dynamic_state {
            let bindings = layout.to_vk_bindings_2ext();
            let attributes = layout.to_vk_attributes_2ext();
            // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
            // synchronises it.
            unsafe { vi_ext.cmd_set_vertex_input(self.recording.vk, &bindings, &attributes); }
        }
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
                vk::PipelineBindPoint::GRAPHICS,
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
        stages: ShaderStages,
        offset: u32,
        data: &T,
    ) -> Result<(), CommandError> {
        // SAFETY: `data` is a live reference to `size_of::<T>()` bytes. Callers must pass a
        // type without padding (plain `#[repr(C)]` data), or uninitialised bytes are read.
        let bytes = unsafe {
            std::slice::from_raw_parts(std::ptr::from_ref::<T>(data).cast::<u8>(), std::mem::size_of::<T>())
        };

        self.push_constants_bytes(layout, stages, offset, bytes)
    }

    pub fn push_constants_bytes(
        &mut self,
        layout: &PipelineLayoutHandle,
        stages: ShaderStages,
        offset: u32,
        bytes: &[u8],
    ) -> Result<(), CommandError> {
        let vk_layout = self.context.resources.pipeline_layouts
            .with(layout, |l| l.vk)
            .map_err(|_| CommandError::InvalidLayout)?;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_push_constants(
                self.recording.vk,
                vk_layout,
                stages.into(),
                offset,
                bytes,
            );
        }

        Ok(())
    }

    pub fn bind_vertex_buffer(
        &mut self,
        binding: u32,
        buffer: &BufferHandle,
        offset: u64,
    ) -> Result<(), CommandError> {
        let vk_buffer = self.context.resources.buffers
            .with(buffer, |b| b.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_bind_vertex_buffers(
                self.recording.vk,
                binding,
                &[vk_buffer],
                &[offset],
            );
        }

        Ok(())
    }

    pub fn bind_index_buffer(
        &mut self,
        buffer: &BufferHandle,
        offset: u64,
        index_type: IndexType,
    ) -> Result<(), CommandError> {
        let vk_buffer = self.context.resources.buffers
            .with(buffer, |b| b.vk)
            .map_err(|_| CommandError::InvalidBuffer)?;

        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_bind_index_buffer(
                self.recording.vk,
                vk_buffer,
                offset,
                index_type.into(),
            );
        }

        Ok(())
    }

    pub fn draw(&mut self, vertex_count: u32, instance_count: u32, first_vertex: u32, first_instance: u32) {
        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_draw(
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
        // SAFETY: `self.recording` is in the recording state, and `&mut self` externally
        // synchronises it.
        unsafe {
            self.context.device.vk.cmd_draw_indexed(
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

impl Drop for RenderPass<'_, '_> {
    fn drop(&mut self) {
        // SAFETY: `RenderPass` is only created by `Recording::begin_rendering`, so rendering is
        // active and ends exactly once, here.
        unsafe { self.context.device.vk.cmd_end_rendering(self.recording.vk); }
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
    let Some(cfg) = rt.render_config.depth_stencil.as_ref() else {
        return Ok((None, None));
    };

    let Some(bind) = rt.depth_stencil.as_ref() else {
        return Ok((None, None));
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

