use graphics::core::{
    device::features::Features,
    pipelines::{
        layout::{PipelineLayout, PipelineLayoutBuilder},
        raster::{GraphicsPipeline, GraphicsPipelineBuilder},
        shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
    },
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

const VERT_SRC: &str = r#"
#version 450
void main() {
    vec2 positions[3] = vec2[](
        vec2(-1.0,  1.0),
        vec2( 1.0,  1.0),
        vec2( 0.0, -1.0)
    );
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"
#version 450
layout(push_constant) uniform PushData {
    vec4 color;
} push;
layout(location = 0) out vec4 outColor;
void main() {
    outColor = push.color;
}
"#;

#[repr(C)]
struct PushData {
    color: [f32; 4],
}

struct State {
    pipeline: GraphicsPipelineHandle,
    layout: PipelineLayoutHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct PushConstantsTest {
    state: Option<State>,
}

impl GfxTest for PushConstantsTest {
    fn name(&self) -> &str { "PushConstants" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .push_constant::<PushData>(ShaderStages::FRAGMENT)
            .build())?;

        let compiler = ShaderCompiler::new();
        let vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;
        let vert = ShaderBinary::from_ir(ctx, vert_ir)?;
        let frag = ShaderBinary::from_ir(ctx, frag_ir)?;

        let pipeline_info = GraphicsPipelineBuilder::new(layout)
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::B8G8R8A8Unorm))
            .no_depth_stencil()
            .build();
        let pipeline = GraphicsPipeline::new(ctx, &pipeline_info, &[&vert, &frag], None)?;

        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;
        ctx.resources.pipeline_layouts.destroy(layout, 0)?;

        self.state = Some(State { pipeline, layout });
        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_ref().unwrap();

        cmd_record.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(acquired_image.sync.acquire_syncpoint)
                .with_dst(SyncPoint::COLOR_ATTACHMENT_WRITE),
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
            let mut pass = cmd_record.begin_rendering(&render_targets)?;
            pass.bind_graphics_pipeline(&state.pipeline)?;
            pass.set_dynamic_state(&dynamic_state);
            pass.push_constants(&state.layout, ShaderStages::FRAGMENT, 0, &PushData {
                color: [0.0, 0.5, 1.0, 1.0],
            })?;
            pass.draw(3, 1, 0, 0);
        }

        cmd_record.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.sync.desired_layout)
                .with_src(SyncPoint::COLOR_ATTACHMENT_WRITE)
                .with_dst(acquired_image.sync.desired_syncpoint),
        ])?;

        Ok(TestStatus::Pass)
    }
}

