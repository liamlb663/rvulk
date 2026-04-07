use graphics::core::device::features::Features;
use graphics::core::pipelines::{
    layout::{PipelineLayout, PipelineLayoutBuilder},
    raster::{GraphicsPipeline, GraphicsPipelineBuilder},
    shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

const LEFT_VERT_SRC: &str = r#"
#version 450
void main() {
    vec2 positions[3] = vec2[](
        vec2(-1.0,  1.0),
        vec2( 0.0, -1.0),
        vec2(-1.0, -1.0)
    );
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
}
"#;

const RIGHT_VERT_SRC: &str = r#"
#version 450
void main() {
    vec2 positions[3] = vec2[](
        vec2(1.0, -1.0),
        vec2(0.0,  1.0),
        vec2(1.0,  1.0)
    );
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"
#version 450
layout(location = 0) out vec4 outColor;
void main() {
    outColor = vec4(1.0, 1.0, 1.0, 1.0);
}
"#;

struct State {
    left_pipeline: GraphicsPipelineHandle,
    right_pipeline: GraphicsPipelineHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct PipelineLibrary {
    state: Option<State>,
}

impl GfxTest for PipelineLibrary {
    fn name(&self) -> &str { "PipelineLibrary" }

    fn required_features(&self) -> Features { Features::PIPELINE_LIBRARY }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let compiler = ShaderCompiler::new();
        let left_vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(LEFT_VERT_SRC),
        )?;
        let right_vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(RIGHT_VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;
        let left_vert = ShaderBinary::from_ir(ctx, left_vert_ir)?;
        let right_vert = ShaderBinary::from_ir(ctx, right_vert_ir)?;
        let frag = ShaderBinary::from_ir(ctx, frag_ir)?;

        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .build_with_name("Joint Layout"))?;

        let frag_pipeline_info = GraphicsPipelineBuilder::new(layout)
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::B8G8R8A8Unorm))
            .library_stages(
                GraphicsPipelineLibraryStages::FRAGMENT_SHADER |
                GraphicsPipelineLibraryStages::FRAGMENT_OUTPUT_INTERFACE
            )
            .no_depth_stencil()
            .build_with_name("Joint Fragment Pipeline");
        let frag_pipeline = GraphicsPipeline::new(ctx, &frag_pipeline_info, &[&frag], None)?;

        let mut vert_pipeline_info = GraphicsPipelineBuilder::new(layout)
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::B8G8R8A8Unorm))
            .library_stages(
                GraphicsPipelineLibraryStages::PRE_RASTERIZATION_SHADERS |
                GraphicsPipelineLibraryStages::VERTEX_INPUT_INTERFACE
            )
            .no_depth_stencil()
            .build();

        vert_pipeline_info.name = Some("left_vert_pipeline_lib".to_string());
        let left_vert_pipeline_lib = GraphicsPipeline::new(ctx, &vert_pipeline_info, &[&left_vert], None)?;

        vert_pipeline_info.name = Some("right_vert_pipeline_lib".to_string());
        let right_vert_pipeline_lib = GraphicsPipeline::new(ctx, &vert_pipeline_info, &[&right_vert], None)?;

        let left_pipeline = GraphicsPipeline::link_with_name(
            ctx,
            layout,
            &[left_vert_pipeline_lib, frag_pipeline],
            None,
            "Left Pipeline"
        )?;

        let right_pipeline = GraphicsPipeline::link_with_name(
            ctx,
            layout,
            &[right_vert_pipeline_lib, frag_pipeline],
            None,
            "Right Pipeline"
        )?;

        self.state = Some(State {
            left_pipeline,
            right_pipeline,
        });

        // Properly drop resources
        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.graphics_pipelines.destroy(frag_pipeline, 0)?;
        ctx.resources.graphics_pipelines.destroy(left_vert_pipeline_lib, 0)?;
        ctx.resources.graphics_pipelines.destroy(right_vert_pipeline_lib, 0)?;
        ctx.resources.graphics_pipelines.destroy(left_pipeline, 0)?;
        ctx.resources.graphics_pipelines.destroy(right_pipeline, 0)?;

        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        ctx: &Arc<Context>,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_ref().unwrap();

        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(PipelineStages::TOP_OF_PIPE, AccessFlags::NONE)
                .with_dst(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE),
        ])?;

        let render_config = RenderConfig::empty(
            RenderParams::single_layer(RenderArea::from_extent(acquired_image.extent)),
        ).with_color(ColorAttachmentConfig::clear_store(ImageFormat::B8G8R8A8Unorm, SampleCount::X1, None));

        let color_binding = ColorTargetBinding::from_view(acquired_image.view, ImageLayout::Attachment)
            .with_clear(ClearColor::ColorFloat([0.0, 0.0, 0.0, 1.0]));

        let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

        let dynamic_state = DynamicState {
            viewport: Some(Viewport::from_extent(acquired_image.extent[0], acquired_image.extent[1])),
            scissor: Some(RenderArea::from_extent(acquired_image.extent)),
            ..Default::default()
        };

        {
            let mut pass = cmd_record.begin_rendering(ctx, &render_targets)?;
            pass.bind_graphics_pipeline(ctx, &state.left_pipeline)?;
            pass.set_dynamic_state(ctx, &dynamic_state);
            pass.draw(3, 1, 0, 0);
            pass.bind_graphics_pipeline(ctx, &state.right_pipeline)?;
            pass.draw(3, 1, 0, 0);
        }

        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.desired_layout)
                .with_src(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE)
                .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_READ),
        ])?;

        Ok(TestStatus::Pass)
    }
}

