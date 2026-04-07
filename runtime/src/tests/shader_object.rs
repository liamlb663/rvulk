use std::sync::Arc;

use graphics::{
    context::Context,
    core::{
        commands::recording::Recording,
        device::features::Features,
        pipelines::{
            layout::{
                PipelineLayout,
                PipelineLayoutBuilder
            },
            shader_object::{ShaderObject, ShaderObjectSet},
            shaders::{compile::{Compiler, ShaderCompiler}, source::ShaderSource}
        },
    },
    prelude::*,
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::{GfxTest, TestStatus};

const VERT_SRC: &str = r#"
#version 450
void main() {
    vec2 positions[3] = vec2[](
        vec2(-0.5,  0.5),
        vec2( 0.5,  0.5),
        vec2(-0.0, -0.5)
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
    vert: ShaderObjectHandle,
    frag: ShaderObjectHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct ShaderObjectTest {
    state: Option<State>,
}

impl GfxTest for ShaderObjectTest {
    fn name(&self) -> &str { "ShaderObjectTest" }

    fn required_features(&self) -> Features { Features::SHADER_OBJECT }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let compiler = ShaderCompiler::new();
        let vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;

        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new().build())?;

        let vert = ShaderObject::new(ctx, &layout, &vert_ir)?;
        let frag = ShaderObject::new(ctx, &layout, &frag_ir)?;

        self.state = Some(State { vert, frag });

        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.shader_objects.destroy(vert, 0)?;
        ctx.resources.shader_objects.destroy(frag, 0)?;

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

        {
            let set = ShaderObjectSet::new(vec![state.frag, state.vert], Some("Shader Object Test Set".to_string()));
            let mut pass = cmd_record.begin_rendering(ctx, &render_targets)?;

            let dynamic_state = DynamicState {
                viewport: Some(Viewport::from_extent(acquired_image.extent[0], acquired_image.extent[1])),
                scissor: Some(RenderArea::from_extent(acquired_image.extent)),
                rasterizer_discard_enable: Some(false),
                cull_mode: Some(CullMode::None),
                front_face: Some(FrontFace::CounterClockwise),
                primitive_topology: Some(PrimitiveTopology::TriangleList),
                primitive_restart_enable: Some(false),
                depth_test_enable: Some(false),
                depth_write_enable: Some(false),
                depth_compare_op: Some(CompareOp::Less),
                depth_bias_enable: Some(false),
                stencil_test_enable: Some(false),
                polygon_mode: Some(PolygonMode::Fill),
                rasterization_samples: Some(SampleCount::X1),
                alpha_to_coverage_enable: Some(false),
                logic_op_enable: Some(false),
                color_blend_enables: Some(smallvec![false]),
                color_blend_equations: Some(smallvec![ColorBlendAttachment::disabled()]),
                color_write_masks: Some(smallvec![ColorComponents::all()]),
                ..Default::default()
            };

            pass.set_dynamic_state(ctx, &dynamic_state);
            pass.bind_shader_object_set(ctx, &set)?;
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

