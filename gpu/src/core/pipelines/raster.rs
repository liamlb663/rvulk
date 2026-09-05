use std::{ffi::CString, sync::Arc};

use ash::vk;

use crate::{
    context::Context,
    core::{device::Device, pipelines::{cache::PipelineCache, shaders::binary::ShaderBinary}},
    prelude::*,
};

#[derive(Debug, thiserror::Error)]
pub enum GraphicsPipelineError {
    #[error("Pipeline creation failed: {0}")]
    Create(vk::Result),
    #[error("Pipeline layout handle is invalid")]
    InvalidLayout,
    #[error("Pipeline library handle is invalid")]
    InvalidLibrary,
}

pub struct GraphicsPipeline {
    pub(crate) vk: vk::Pipeline,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl GraphicsPipeline {
    pub fn new(
        context: &Context,
        info: &GraphicsPipelineInfo,
        shaders: &[&ShaderBinary],
        cache: Option<&PipelineCache>,
    ) -> Result<GraphicsPipelineHandle, GraphicsPipelineError> {
        let vk_layout = context.resources.pipeline_layouts
            .with(&info.layout, |l| l.vk)
            .map_err(|_| GraphicsPipelineError::InvalidLayout)?;

        // Which stages are needed?
        let stages = match info.library_stages {
            GraphicsPipelineLibraryStageInfo::Monolithic => None,
            GraphicsPipelineLibraryStageInfo::Library(stages) => Some(stages),
        };

        let has_pre_raster   = stages.is_none_or(|s| s.contains(GraphicsPipelineLibraryStages::PRE_RASTERIZATION_SHADERS));
        let has_frag_shader  = stages.is_none_or(|s| s.contains(GraphicsPipelineLibraryStages::FRAGMENT_SHADER));
        let has_frag_output  = stages.is_none_or(|s| s.contains(GraphicsPipelineLibraryStages::FRAGMENT_OUTPUT_INTERFACE));

        let entry_points: Vec<CString> = shaders.iter()
            .map(|s| CString::new(s.entry.as_str()).unwrap_or_default())
            .collect();

        let shader_stages: Vec<vk::PipelineShaderStageCreateInfo> = shaders.iter()
            .zip(entry_points.iter())
            .filter(|(s, _)| match s.stage {
                ShaderStage::Vertex   => has_pre_raster,
                ShaderStage::Fragment => has_frag_shader,
                ShaderStage::Compute  => false,
            })
            .map(|(s, entry)| {
                let stage_flag = match s.stage {
                    ShaderStage::Vertex   => vk::ShaderStageFlags::VERTEX,
                    ShaderStage::Fragment => vk::ShaderStageFlags::FRAGMENT,
                    ShaderStage::Compute  => vk::ShaderStageFlags::COMPUTE,
                };
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(stage_flag)
                    .module(s.vk)
                    .name(entry.as_c_str())
            })
            .collect();

        // Dynamic state (computed early — needed to configure viewport state counts)
        let vk_dynamic_states = info.dynamic_state.to_vk_states();

        // Pre-raster state
        let vk_bindings: Vec<vk::VertexInputBindingDescription>;
        let vk_attributes: Vec<vk::VertexInputAttributeDescription>;

        let vertex_input = if let Some(layout) = &info.vertex_input {
            vk_bindings = layout.to_vk_bindings();
            vk_attributes = layout.to_vk_attributes();
            vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&vk_bindings)
                .vertex_attribute_descriptions(&vk_attributes)
        } else {
            vk_bindings = Vec::new();
            vk_attributes = Vec::new();
            vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&vk_bindings)
                .vertex_attribute_descriptions(&vk_attributes)
        };

        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(info.topology.into())
            .primitive_restart_enable(false);

        let vp_count = u32::from(!vk_dynamic_states.contains(&vk::DynamicState::VIEWPORT_WITH_COUNT));
        let sc_count = u32::from(!vk_dynamic_states.contains(&vk::DynamicState::SCISSOR_WITH_COUNT));

        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(vp_count)
            .scissor_count(sc_count);

        let rs = &info.rasterization;
        let (bias_enable, bias_constant, bias_clamp, bias_slope) = match rs.depth_bias {
            Some(b) => (true, b.constant_factor, b.clamp, b.slope_factor),
            None    => (false, 0.0, 0.0, 0.0),
        };
        let rasterization = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(rs.polygon_mode.into())
            .cull_mode(rs.cull_mode.into())
            .front_face(rs.front_face.into())
            .line_width(rs.line_width)
            .depth_clamp_enable(rs.depth_clamp)
            .depth_bias_enable(bias_enable)
            .depth_bias_constant_factor(bias_constant)
            .depth_bias_clamp(bias_clamp)
            .depth_bias_slope_factor(bias_slope)
            .rasterizer_discard_enable(false);

        // Fragment shader state
        let depth_stencil = info.depth_stencil.as_ref().map(|ds| {
            let (bounds_test, min_depth_bounds, max_depth_bounds) = match ds.depth_bounds {
                Some((min, max)) => (true, min, max),
                None             => (false, 0.0, 1.0),
            };
            vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(ds.depth_test)
                .depth_write_enable(ds.depth_write)
                .depth_compare_op(ds.depth_compare.into())
                .depth_bounds_test_enable(bounds_test)
                .min_depth_bounds(min_depth_bounds)
                .max_depth_bounds(max_depth_bounds)
                .stencil_test_enable(ds.stencil_test)
                .front(ds.front.into())
                .back(ds.back.into())
        });

        // Fragment output state
        let ms = &info.multisample;
        let (sample_shading_enable, min_sample_shading) = match ms.sample_shading {
            Some(v) => (true, v),
            None    => (false, 0.0),
        };
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(ms.samples.into())
            .sample_shading_enable(sample_shading_enable)
            .min_sample_shading(min_sample_shading);

        let vk_attachments: Vec<vk::PipelineColorBlendAttachmentState> = info.color_blend
            .attachments.iter().map(|a| {
                vk::PipelineColorBlendAttachmentState::default()
                    .blend_enable(a.blend_enable)
                    .src_color_blend_factor(a.src_color.into())
                    .dst_color_blend_factor(a.dst_color.into())
                    .color_blend_op(a.color_op.into())
                    .src_alpha_blend_factor(a.src_alpha.into())
                    .dst_alpha_blend_factor(a.dst_alpha.into())
                    .alpha_blend_op(a.alpha_op.into())
                    .color_write_mask(a.write_mask.into())
            })
            .collect();
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .logic_op_enable(false)
            .attachments(&vk_attachments)
            .blend_constants(info.color_blend.blend_constants);

        let color_formats: Vec<vk::Format> = info.rendering.color_formats.iter()
            .map(|&f| f.into())
            .collect();
        let mut rendering_info = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&color_formats)
            .depth_attachment_format(info.rendering.depth_format.map_or(vk::Format::UNDEFINED, vk::Format::from))
            .stencil_attachment_format(info.rendering.stencil_format.map_or(vk::Format::UNDEFINED, vk::Format::from));

        // Dynamic state
        let dynamic_state = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&vk_dynamic_states);

        // Library stage info for pNext when creating a library piece
        let mut library_create_info = vk::GraphicsPipelineLibraryCreateInfoEXT::default()
            .flags(stages.unwrap_or_default().into());

        // Compose create info — only attach state belonging to the active stages
        let flags = if info.library_stages.is_library() {
            vk::PipelineCreateFlags::LIBRARY_KHR
        } else {
            vk::PipelineCreateFlags::empty()
        };

        let mut create_info = vk::GraphicsPipelineCreateInfo::default()
            .flags(flags)
            .stages(&shader_stages)
            .dynamic_state(&dynamic_state)
            .layout(vk_layout);

        if info.library_stages.is_library() {
            create_info = create_info.push_next(&mut library_create_info);
        }

        if has_pre_raster {
            create_info = create_info
                .vertex_input_state(&vertex_input)
                .input_assembly_state(&input_assembly)
                .viewport_state(&viewport_state)
                .rasterization_state(&rasterization);
        }

        if has_frag_shader && let Some(ds) = depth_stencil.as_ref() {
            create_info = create_info.depth_stencil_state(ds);
        }

        if has_frag_output {
            create_info = create_info
                .multisample_state(&multisample)
                .color_blend_state(&color_blend);
        }

        create_info = create_info.push_next(&mut rendering_info);

        let pipeline = unsafe {
            context.device.vk
                .create_graphics_pipelines(
                    cache.map_or(vk::PipelineCache::null(), super::cache::PipelineCache::vk_pipeline_cache),
                    &[create_info],
                    None,
                )
                .map_err(|(_, e)| GraphicsPipelineError::Create(e))?
        };

        let gfx_pipeline = Self {
            vk: pipeline[0],
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_graphics_pipeline(&gfx_pipeline, name);
        }

        Ok(context.resources.graphics_pipelines.insert(gfx_pipeline))
    }

    fn build_linked(
        context: &Context,
        layout: PipelineLayoutHandle,
        libraries: &[GraphicsPipelineHandle],
        cache: Option<&PipelineCache>,
    ) -> Result<Self, GraphicsPipelineError> {
        let vk_layout = context.resources.pipeline_layouts
            .with(&layout, |l| l.vk)
            .map_err(|_| GraphicsPipelineError::InvalidLayout)?;

        let vk_libraries: Vec<vk::Pipeline> = libraries.iter()
            .map(|h| context.resources.graphics_pipelines.with(h, |p| p.vk))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| GraphicsPipelineError::InvalidLibrary)?;

        let mut library_link_info = vk::PipelineLibraryCreateInfoKHR::default()
            .libraries(&vk_libraries);

        let create_info = vk::GraphicsPipelineCreateInfo::default()
            .layout(vk_layout)
            .push_next(&mut library_link_info);

        let pipeline = unsafe {
            context.device.vk
                .create_graphics_pipelines(
                    cache.map_or(vk::PipelineCache::null(), super::cache::PipelineCache::vk_pipeline_cache),
                    &[create_info],
                    None,
                )
                .map_err(|(_, e)| GraphicsPipelineError::Create(e))?
        };

        Ok(Self {
            vk: pipeline[0],
            device: Arc::clone(&context.device),
            name: None,
        })
    }

    /// Links previously compiled pipeline library pieces into a full pipeline.
    pub fn link(
        context: &Context,
        layout: PipelineLayoutHandle,
        libraries: &[GraphicsPipelineHandle],
        cache: Option<&PipelineCache>,
    ) -> Result<GraphicsPipelineHandle, GraphicsPipelineError> {
        let gfx_pipeline = Self::build_linked(context, layout, libraries, cache)?;
        Ok(context.resources.graphics_pipelines.insert(gfx_pipeline))
    }

    pub fn link_with_name(
        context: &Context,
        layout: PipelineLayoutHandle,
        libraries: &[GraphicsPipelineHandle],
        cache: Option<&PipelineCache>,
        name: impl Into<String>,
    ) -> Result<GraphicsPipelineHandle, GraphicsPipelineError> {
        let mut gfx_pipeline = Self::build_linked(context, layout, libraries, cache)?;

        let name = name.into();
        context.debug_utils.name_graphics_pipeline(&gfx_pipeline, &name);
        gfx_pipeline.name = Some(name);

        Ok(context.resources.graphics_pipelines.insert(gfx_pipeline))
    }
}

impl Drop for GraphicsPipeline {
    fn drop(&mut self) {
        unsafe { self.device.vk.destroy_pipeline(self.vk, None); }
    }
}

pub struct GraphicsPipelineBuilder {
    layout: PipelineLayoutHandle,
    topology: PrimitiveTopology,
    rasterization: RasterizationState,
    multisample: MultisampleState,
    depth_stencil: Option<DepthStencilState>,
    color_blend: ColorBlendState,
    dynamic_state: DynamicStateConfig,
    rendering: PipelineRenderingInfo,
    library_stages: GraphicsPipelineLibraryStageInfo,
    vertex_input: Option<VertexLayout>,
    name: Option<String>,
}

impl GraphicsPipelineBuilder {
    #[must_use]
    pub fn new(layout: PipelineLayoutHandle) -> Self {
        Self {
            layout,
            topology: PrimitiveTopology::TriangleList,
            rasterization: RasterizationState::default(),
            multisample: MultisampleState::default(),
            depth_stencil: None,
            color_blend: ColorBlendState::default(),
            dynamic_state: DynamicStateConfig::VIEWPORT | DynamicStateConfig::SCISSOR,
            rendering: PipelineRenderingInfo::default(),
            library_stages: GraphicsPipelineLibraryStageInfo::Monolithic,
            vertex_input: None,
            name: None,
        }
    }

    #[must_use]
    pub fn topology(mut self, topology: PrimitiveTopology) -> Self {
        self.topology = topology;
        self
    }

    #[must_use]
    pub fn rasterization(mut self, rasterization: RasterizationState) -> Self {
        self.rasterization = rasterization;
        self
    }

    #[must_use]
    pub fn multisample(mut self, multisample: MultisampleState) -> Self {
        self.multisample = multisample;
        self
    }

    #[must_use]
    pub fn depth_stencil(mut self, depth_stencil: DepthStencilState) -> Self {
        self.depth_stencil = Some(depth_stencil);
        self
    }

    #[must_use]
    pub fn no_depth_stencil(mut self) -> Self {
        self.depth_stencil = None;
        self
    }

    #[must_use]
    pub fn color_blend(mut self, color_blend: ColorBlendState) -> Self {
        self.color_blend = color_blend;
        self
    }

    #[must_use]
    pub fn dynamic_state(mut self, dynamic_state: DynamicStateConfig) -> Self {
        self.dynamic_state = dynamic_state;
        self
    }

    #[must_use]
    pub fn dynamic_state_from(mut self, state: &DynamicState) -> Self {
        self.dynamic_state = state.to_flags();
        self
    }

    #[must_use]
    pub fn rendering(mut self, rendering: PipelineRenderingInfo) -> Self {
        self.rendering = rendering;
        self
    }

    #[must_use]
    pub fn library_stages(mut self, stages: GraphicsPipelineLibraryStages) -> Self {
        self.library_stages = GraphicsPipelineLibraryStageInfo::Library(stages);
        self
    }

    #[must_use]
    pub fn vertex_input(mut self, layout: VertexLayout) -> Self {
        self.vertex_input = Some(layout);
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    #[must_use]
    pub fn build(self) -> GraphicsPipelineInfo {
        GraphicsPipelineInfo {
            layout: self.layout,
            topology: self.topology,
            rasterization: self.rasterization,
            multisample: self.multisample,
            depth_stencil: self.depth_stencil,
            color_blend: self.color_blend,
            dynamic_state: self.dynamic_state,
            rendering: self.rendering,
            library_stages: self.library_stages,
            vertex_input: self.vertex_input,
            name: self.name,
        }
    }

    pub fn build_with_name(self, name: impl Into<String>) -> GraphicsPipelineInfo {
        GraphicsPipelineInfo {
            layout: self.layout,
            topology: self.topology,
            rasterization: self.rasterization,
            multisample: self.multisample,
            depth_stencil: self.depth_stencil,
            color_blend: self.color_blend,
            dynamic_state: self.dynamic_state,
            rendering: self.rendering,
            library_stages: self.library_stages,
            vertex_input: self.vertex_input,
            name: Some(name.into()),
        }
    }
}

